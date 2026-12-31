//! The third act's stretch of the main line, and the end: from Rivington to the credits.
//!
//! The way with the fewest fights the story allows: Gortash's coronation is seen and his alliance taken, the Murder
//! Tribunal is fought for Sarevok's amulet, Orin falls in her temple, and with her stone in hand Gortash is met again
//! and a pact made with him (his stone then comes to the pool with him). At the end the Emperor is given the stones.

use super::*;
use crate::play::story::HOST;

/// The waypoint before Sharess' Caress, the first beyond the checkpoint.
const CROSSING_WAYPOINT: &str = "S_WYR_SharessCaress_WaypointShrine_afe388e1-dc13-41ec-a5df-7bfdc8048637";
/// The checkpoint let the party through, or the party has come round it.
pub(crate) const SOUTH_PASSED: &str = "WYR_South_State_AccessGranted_3339af4f-3214-4d10-aaab-3d3511b9ab74";
/// The guard at Wyrm's Rock's drawbridge.
const BRIDGE_GUARD: &str = "S_WYR_WyrmRock_SouthBridgeGuard_001_44b0baf1-84e8-4a67-bf45-81ee304bc731";
/// The drawbridge was lowered for the party.
const BRIDGE_PASSED: &str = "WYR_WyrmRock_SouthBridge_State_GainedAccess_4002c43d-55f3-4d1c-b170-f0ffa1f6b5fd";
/// The pass to the coronation that lies by the bath in the nymph's room of Sharess' Caress (nobody's: its guest is past owning it).
const CORONATION_PASS: &str = "S_WYR_SharessCaress_CoronationAccessPass_50daa914-92be-49e3-974c-521c44121ffb";
/// The drawbridge itself: it opens some seconds after the party was let in.
const SOUTH_BRIDGE: &str = "S_WYR_WyrmRock_SouthBridge_9e8dab1b-b39e-4c73-8621-9bbeee61baab";
/// The party was let in and the bridge is down to walk over (or what it was to lead to is past).
const BRIDGE_DOWN: Done = Done::Either(&Done::Both(&Done::Flag(BRIDGE_PASSED), &Done::Opened(SOUTH_BRIDGE)), &Done::Either(&Done::Flag(CROWNED), &Done::Flag(GORTASH_MET)));
/// Gortash.
pub(super) const GORTASH: &str = "S_GLO_Gortash_b878a854-f790-4999-95c4-3f20f00f65ac";
/// His coronation is over (cleared again as the party leaves the level: the flag shares a group with his office's).
const CROWNED: &str = "WYR_KillDirectorGortash_State_AfterCeremony_a05a6945-21ad-400d-80bc-7b4934571c57";
/// He was met (set at the coronation, and kept).
const GORTASH_MET: &str = "GLO_Gortash_HasMet_74cffb8f-fc93-4c67-a12e-aa2cc8890291";
/// Nina Dortmell, the child who means to raise her brother in the Lower City's graveyard (Act3b_LOW_KurwinCoffin.txt).
const NINA: &str = "S_LOW_KurwinCoffin_KidNecromancer_2be44da8-cada-4e84-a788-fc9813fa651e";
/// What she is at was heard of her (kept on the one who spoke with her, not on her: talked to twice over for it and given up as told nothing, 2026-12-25).
const NINA_MET: &str = "LOW_KurwinCoffin_HasMet_KidNecromancer_2035071a-7172-af46-9542-4b068c336668";
/// Mortarch Scyre of Kelemvor, who keeps the graveyard.
const MORTARCH: &str = "S_LOW_KurwinCoffin_KelemvorPriestess_74f08242-30d7-4ad5-a0d7-36aa75b213cc";
/// She was told of Nina, and goes to her.
const MORTARCH_TOLD: &str = "LOW_KurwinCoffin_State_PriestessSavingNina_17dd161f-0656-39b4-b5f0-c945fe5bc679";
/// Nina's matter is settled: she lets her brother rest (every one of the dead she would have raised is paid for as if it were struck
/// down), she ran away, or she raised him.
const NINA_SETTLED: Done = Done::Either(
    &Done::Flag("LOW_KurwinCoffin_State_PriestessAndNecromancer_WontRaiseBrother_278ab1a1-8117-79d6-26e2-1a85e4dbbc90"),
    &Done::Either(
        &Done::Flag("LOW_KurwinCoffin_State_PriestessAndNecromancer_NinaRanAway_99e9aa29-9d46-312f-dbc6-b40e528497fc"),
        &Done::Flag("LOW_KurwinCoffin_State_KidNecromancer_RaisedBrotherFromDead_50f20126-fafe-f712-8e3d-08d521ea183d"),
    ),
);
/// The great press in the cellar of the Baldur's Mouth's house (Act3b_LOW_BaldursMouthGazette.txt): a gremlin, Jelliwig, lives in it.
const PRESS: &str = "S_LOW_BaldursMouth_BigMagicalPress_a6468d7c-2e5d-4cfb-a80d-fc5771c5795a";
/// The gremlin was met: an inspiration of the Sage's (Gale is one; the party shares the points).
const GREMLIN_MET: &str = "LOW_BaldursMouth_HasMet_PrinterGremlin_f89f6d6f-17dc-4089-acb9-e859beec6e75";
/// The press runs at full tilt, and nobody is to be met in it.
const PRESS_JAMMED: &str = "LOW_BaldursMouth_State_PrinterJammed_f1e28436-528e-4607-ac58-acbb73065b4e";
/// The boards nailed over the two doors of Crimson Draughts, the house of the blood merchant Araj, who is not at home in this game
/// (Act3b_LOW_BloodMerchantExplosive.txt): with one broken its door unlocks, and the key to the laboratory's hatch lies within.
const DRAUGHTS_BOARDS: [&str; 2] = ["S_LOW_BloodMerchant_Barricade_000_f211d987-614c-4511-b88b-9a70e88741cd", "S_LOW_BloodMerchant_Barricade_001_0b35a759-2c9d-4540-a0df-2c10790bfb2b"];
/// Either is broken.
pub(super) const DRAUGHTS_OPEN: Done = Done::Either(&Done::Destroyed(DRAUGHTS_BOARDS[0]), &Done::Destroyed(DRAUGHTS_BOARDS[1]));
/// The boards over the door of Franc Peartree's house, which the Flaming Fist have nailed shut (Act3b_LOW_SerialKiller_General.txt).
const PEARTREE_BOARDS: &str = "S_LOW_SerialKiller_PeartreeBarricade_021bcbd0-4d19-47c0-8b5e-38e2ec1bdb25";
/// Clotilde, who leads the Bhaalists in wait in Bloomridge Park (Act3b_LOW_Park.txt).
const CLOTILDE: &str = "S_LOW_Park_Bhaal_Leader_ecb818a4-d67d-4e7f-b917-552654a4cb61";
/// The two strongest of them.
const PARK_ASSASSINS: [&str; 2] = ["S_LOW_Park_BhaalAssassin03_f28f8cd6-dc57-434e-a3ac-ed13cd9ed952", "S_LOW_Park_BhaalAssassin05_3eef8b7b-f06e-4afb-b4c7-c21bb6dd0268"];
/// The button by the wine racks of the Elfsong's cellar, and the cask it opens, the Knights of the Shield's hideout behind it.
const CASK_BUTTON: &str = "S_LOW_Elfsong_HiddenButton_88609209-1e67-4792-8606-155cc039d1bc";
/// The cask.
const CASK: &str = "S_LOW_Elfsong_SecretDoor_0c7833f6-740c-47fb-b4a0-dec5eaa53cbd";
/// Ch'r'ai Har'rak, who leads the githyanki that wait in the hideout's hall for the Astral Prism.
const HARRAK: &str = "S_LOW_Elfsong_GithyankiShield_Paladin_54467aa9-33dd-41c4-bd77-87a71ed22c16";
/// They are beaten, or were sent away.
const GITH_BEATEN: &str = "LOW_Elfsong_State_GithDefeated_e71ce258-1948-4a32-8834-9e4a6d3e2446";
/// Head Clerk Meadhoney, at the Counting House's counter (Act3b_LOW_CountingHouse.txt).
const HEAD_CLERK: &str = "S_LOW_CountingHouse_HeadClerk_14f97819-1e07-4758-9ca8-d7802c610c43";
/// He gave the party a pass to the vaults.
const VAULT_PASS: &str = "LOW_CountingHouse_State_HeadClerkGavePass_bc3d6237-d027-479c-b965-d1b469552e61";
/// The guard at the stairs down from its lobby, and the one before its vaults.
pub(crate) const BANK_GUARDS: [&str; 2] = ["S_LOW_CountingHouse_LobbyMainGuard_812a2565-3c84-4c47-9255-5d66d840ede4", "S_LOW_CountingHouse_VaultMainGuard_936953b6-059b-4ed6-b03a-5d1b340f8889"];
/// The bank is at war with the party: the guard at its stairs fell, or its clerks fled and are not coming back.
const BANK_AT_WAR: Done = Done::Either(&Done::Dead(BANK_GUARDS[0]), &Done::Gone(HEAD_CLERK));
/// The first lets the party down the stairs: its trespassing is over.
pub(crate) const BANK_STAIRS: &str = "LOW_CountingHouse_State_PassedLobbyCheckpoint_085b0568-d4e7-72f4-9281-712589a0733c";
/// The second lets it into the vaults.
pub(crate) const BANK_VAULTS: &str = "LOW_CountingHouse_State_PassedVaultCheckpoint_b67acf0a-5a0e-f363-293e-d913b5bce599";
/// The button that takes the trap off its vaults' checkpoint, and the flags of the trap sprung and off.
const BANK_BUTTON: &str = "S_LOW_CountingHouse_VaultTrapDisarm_e38baa9a-44b3-4333-9943-0304b78825aa";
/// The trap was sprung: the gates are shut.
const BANK_TRAP_SPRUNG: &str = "LOW_CountingHouse_State_VaultCheckpointTrapTriggered_7a29cd4d-061a-4f7a-b362-a1db8cb26728";
/// It is off: they are open.
const BANK_TRAP_OFF: &str = "LOW_CountingHouse_State_VaultCheckpointTrapDisarmed_6f1f7cad-4ab8-48d2-8638-c5d1316f629f";
/// Aelis Siryasius, the mad sorcerer of the sewers, and his grease (Act3b_LOW_SewerBoosters.txt).
const AELIS: &str = "S_LOW_FireWizard_5a4f7f77-43c9-4f84-b3f4-4076d876ccde";
/// He was talked down: he and his are paid for.
const AELIS_CALM: &str = "LOW_Sewer_State_FireWizardPeace_dc00f52a-cbc2-c709-80a5-a291a97829da";
/// Blythe, who leads the Bhaalists that shoot at refugees in the sewers.
const BLYTHE: &str = "S_LOW_Bhaalist01_336fe388-afbe-4b9b-a86e-aec927658019";
/// They are beaten.
const SHOOTERS_BEATEN: &str = "LOW_Sewer_State_BaahlShootersDefeated_deb6b4eb-4b04-40c3-9749-e42003d77b88";
/// Two of the three Bhaalists who guard the sluice gate of the Stone Lord's hideout (Act3b_LOW_MinscHideout.txt).
const SLUICE_GUARDS: [&str; 2] = ["S_LOW_MinscHideout_SluiceGuard_000_344ca9a0-d7ac-4a22-b859-6e99b6c45a18", "S_LOW_MinscHideout_SluiceGuard_002_c24f4c4a-58ad-4c82-b968-5eb7c422993c"];
/// Mirie, who keeps the desk of the House of Grief (Act3b_LOW_HouseOfGrief.txt).
const MIRIE: &str = "S_LOW_GriefAttendant_2d74b412-6ed8-438a-b229-6cee7a48acca";
/// She gave leave to go into the Mapping Room.
const GRIEF_LEAVE: &str = "LOW_HouseOfGrief_State_GotPermissionToEnter_f9e76b17-2592-48aa-8546-e86e4c0efceb";
/// The bench of the Mapping Room, where Viconia's likeness speaks to who sits down.
const GRIEF_BENCH: &str = "S_LOW_GriefBench_a282c6af-9767-4022-8a20-7cd3f6ac4754";
/// The wall behind the altar that opens once she has spoken to Shadowheart.
const GRIEF_WALL: &str = "S_LOW_SecretDoor_309650e9-6013-449e-a487-6d6d348d82bd";
/// The door behind it, down to the Cloister of Sombre Embrace.
const TO_CLOISTER: &str = "S_DOOR_Invisible_A_ToGrotto_fb614206-fede-4849-969c-a2f71ab33c6a";
/// Where the Cloister's fight is fought from: the corridor behind the hall's round door (the stair comes down from the door at (-312, 51, -1611) and the
/// corridor runs west along z = -1650 to the door at x = -358, 13 m on).
const CLOISTER_STAGE: crate::bridge::osi::Pos = [-345.0, 36.0, -1650.0];
/// Viconia DeVir, in her hall there (Act3b_LOW_SharGrotto.txt).
const VICONIA: &str = "S_LOW_Viconia_b1ea974d-96fb-47ca-b6d9-9c85fcb69313";
/// Shadowheart was given up to her: she is lost for good.
const SOLD: &str = "LOW_SharGrotto_Event_SurrenderShadowheart_bfc7f3b7-4e58-44e1-bb58-131ee77fc0ad";
/// Viconia is done with: she was beaten, or no Shadowheart is there to be asked for.
const VICONIA_DONE: Done = Done::Either(&Done::Flag("LOW_Grotto_State_ViconiaDefeated_8e27eb4e-8d52-4966-8aa4-e658ff595097"), &Done::Apart(SHADOWHEART));
/// Shadowheart's father, chained in the Chamber of Loss behind Viconia's hall with her mother: spoken to with Shadowheart by, he is
/// what brings on her last choice.
const HER_FATHER: &str = "S_LOW_ShadowheartFather_c12d561f-beae-4ef6-917e-0bec2f829449";
/// Shadowheart's business in the cloister is over, whichever way she chose.
const PARENTS_DONE: &str = "ORI_Shadowheart_State_ConcludedGrotto_438098b7-3b50-48d6-ac53-6960b2849e10";
/// She let her parents die to be rid of Shar's curse.
const PARENTS_DEAD: &str = "ORI_Shadowheart_State_RejectShar_KilledParents_e9060caf-66b0-4701-8dfd-5ae1125f5afd";
/// They were killed before her eyes (or behind her back: she leaves for it).
const PARENTS_FELLED: &str = "LOW_SharGrotto_State_DefeatedParents_a97d7fe5-340d-4b78-b38a-1949627698bf";
/// The party is down in the cloister, or done there. (Told by Viconia's hall, the steps that only lead to her wait for its level too.)
pub(super) const IN_CLOISTER: Done = Done::Either(&Done::Near(VICONIA, 130.0), &VICONIA_DONE);
/// Cora Highberry, whose wine festival the Bhaalist Dolor means to end in murder.
const CORA: &str = "S_LOW_CoraHighberry_8a520cf7-c5da-419f-bdd4-792b27c5c679";
/// The Bhaalists' list of targets (UNI_LOW_TargetList) that lies by Alexander Rainforest's body, upstairs in his home.
const RAINFOREST_LIST: &str = "S_LOW_SerialKiller_AlexanderList_8a5c66a4-846c-404c-b54e-c59dd96d0002";
/// The one that lies in Franc Peartree's house.
const PEARTREE_LIST: &str = "S_LOW_SerialKiller_FrancList_404b24c7-8857-4470-87a7-8af142c0a9f5";
/// The list was read: only then does Dolor come to the wine festival (or once Valeria has sent the party after him).
const KNOWS_TARGETS: &str = "LOW_SerialKiller_Knows_TargetList_262314d1-43bf-4ea5-ae23-4a77bfab2671";
/// The murders are looked into, or past it.
const ON_THE_MURDERS: Done = Done::Either(&Done::Flag(KNOWS_TARGETS), &Done::Either(&Done::Flag(DOLOR_DEAD), &Done::Either(&Done::Flag(KNOWS_WORD), &Done::Flag(CELLAR_OPEN))));
/// Dolor, the Bhaalist serial killer.
const DOLOR: &str = "S_LOW_Dolor_55837c0f-0171-4020-a4a3-dd6de7ffc134";
/// He is dead.
const DOLOR_DEAD: &str = "LOW_SerialKiller_State_DolorIsDead_fa48e3fe-dc3c-b5c5-09f1-039a5b6974cf";
/// He has moved on from Cora Highberry's festival to the next on his list, Figaro Pennygood at the Facemaker's Boutique.
const DOLOR_AT_FIGARO: &str = "LOW_SerialKiller_State_DolorAtFigaro_0c0df309-ff40-f3ef-9df4-c37b86f6e666";
/// Nothing more is wanted of him: he is dead, the word he knows is known, or its door stands open.
const DOLOR_DONE_WITH: Done = Done::Either(&Done::Flag(DOLOR_DEAD), &Done::Either(&Done::Flag(KNOWS_WORD), &Done::Flag(CELLAR_OPEN)));
/// Orin's note to him, in his pack: it holds the Murder Tribunal's word of passage.
const ORIN_NOTE: &str = "S_LOW_SerialKiller_NoteFromOrin_9c029a99-2636-4c19-9ff3-c7564a91cd35";
/// The word of passage is known (by the note taken or read: the cellar door offers no guess at it).
const KNOWS_WORD: &str = "LOW_MurderTribunal_Knows_WordOfPassage_839150e6-d168-4c89-a980-68b9e9f60556";
/// The pass that walks all of Wyrm's Crossing, and the hunt for what is left in it.
const CROSSING_WALK: &str = "walk every corner of Wyrm's Crossing";
/// The hunt that follows it.
const CROSSING_HUNT: &str = "strike down what is left in Wyrm's Crossing";
/// The pass that walks all of Wyrm's Rock Fortress.
const ROCK_WALK: &str = "walk every corner of Wyrm's Rock Fortress";
/// The hunt that follows it.
const ROCK_HUNT: &str = "strike down what is left in Wyrm's Rock Fortress";
/// Wyrm's Rock turned against the party (a blow at the coronation): the last save.
pub(super) const ALERT: &str = "WYR_WyrmRock_State_AlertState_3d238a15-bb39-411a-8023-23385c98f2b8";
/// The way from Wyrm's Crossing into the Lower City.
pub(in crate::play::story) const TO_LOWER_CITY: &str = "S_WYR_LevelSwapTeleporter_Heapside_e10905f8-7b12-491f-aedb-bb9300cf721c";
/// The way back from the Lower City to Wyrm's Rock.
pub(in crate::play::story) const TO_WYRMS_ROCK: &str = "S_CTY_LevelSwapTeleporter_WYR_a5d1397a-db63-4b9d-bbe3-4b1b056260e2";
/// Orin's stone was taken.
const ORIN_STONE: &str = "GLO_EmperorPrelude_State_OrinStoneCollected_3e629422-74fd-49d0-9e15-d078f6a9c02c";
/// What the Lower City waits on: the party at level 10, or its hunt in Rivington given up. Given up short of the level, everything given up on this
/// map is taken up again, round after round, and the crossing is never made short (`progress::taken_up_again`, [`INTO_THE_CITY`]): the user,
/// 2026-12-21, "level 9 so close, farm the exp in level 9 map only for level 9 to 10". (A gate of the level alone stood the line still, and its
/// hunt was taken up again and given up once a second for minutes, nothing else done.)
const TEN_FOR_THE_CITY: Done = grown!("grow to level 10 for the Lower City", 10);
/// The crossings into the Lower City, never made short of the level the city asks (see [`TEN_FOR_THE_CITY`]).
pub(super) const INTO_THE_CITY: [&str; 2] = ["go on into the Lower City with Jaheira", "go on into the Lower City"];
/// Entharl Danthelon, of the Dancing Axe on Wyrm's Crossing, who keeps the way down to the Harpers in his cellar (Act3_WYR_Danthelon.txt).
const DANTHELON: &str = "S_WYR_Danthelon_3570c049-effb-4839-aaae-c628b5d01456";
/// The key he gives to the cellar's door.
const AXE_KEY: &str = "S_WYR_DoorToDoppelgangersKey_f678f361-79d5-4f12-8f49-4917b55786a1";
/// Geraldus, the one true Harper left down there among the doppelgangers that took the others' places.
const REAL_HARPER: &str = "S_WYR_Axe_RealHarper_76b789cf-7d4f-431a-abba-90b12de21ec7";
/// The four doppelganger assassins (level 8 each).
const AXE_ASSASSINS: &[&str] = &[
    "S_WYR_Axe_DoppelgangerAssassin_001_7867564d-583d-4558-a927-1508ea61cf75",
    "S_WYR_Axe_DoppelgangerAssassin_002_ba5b21ad-bcc4-407c-85a3-f0448a7094b5",
    "S_WYR_Axe_DoppelgangerAssassin_003_b3ebb78f-2102-496a-b277-27ac214a88ca",
    "S_WYR_Axe_DoppelgangerAssassin_004_d2d5409c-4196-42b1-b641-b32db6ac04e7",
];
/// Set when all four are beaten for good (`DB_GLO_DefeatCounter_AllPermaDefeatedGlobalFlag("WYR_Axe_Assassins")`).
const AXE_ASSASSINS_DEAD: Done = Done::Flag("WYR_Axe_State_DoppelgangersDead_416b80ee-d87d-4980-90e4-bee004151544");
/// The party has the cellar's key, was told of the Harpers there, or is past them.
const AXE_KEY_HAD: Done = Done::Either(&Done::Held(AXE_KEY), &Done::Either(&Done::Flag("WYR_Axe_HasKey_fad39b1f-fcac-4453-bafe-916f7e831cc7"), &AXE_ASSASSINS_DEAD));
/// Jaheira stays of the company as the party first comes to the Lower City whatever party she is in (GLO_Companion_Jaheira.txt): recruited for
/// good, or told of the Harpers at Danthelon's Dancing Axe, in camp or in her own talk in the party.
const JAHEIRA_STAYS: Done = Done::Either(
    &Done::Flag("GLO_Jaheira_State_HasBeenRecruited_3a6e5580-d551-4cbb-add9-3e97f92fb371"),
    &Done::Either(&Done::Flag("GLO_Jaheira_Knows_HarpersAtDanthelon_3d66ab2d-7997-3a14-8fcc-9291a8802c5c"), &Done::Flag("Jaheira_InParty_SpokeOfDanthelonAttack_14ca0fbc-65b8-42ef-8ca7-25fc288a9da8")),
);
/// The tombstone shop's painting that bars the button behind it.
const PAINTING: &str = "S_LOW_MurderTribunal_Bookcase_Painting_7eedb33f-b33e-477b-84e9-6159c3b15e86";
/// The button behind it.
const BOOKCASE_BUTTON: &str = "S_LOW_MurderTribunal_Bookcase_Button_2e18ba69-b6b1-486e-8acf-c24e32dac5b6";
/// The cellar door under the shop, opened by its password.
const CELLAR_DOOR: &str = "S_LOW_MurderTribunal_CellarDoor_1aa896d7-f2ad-4430-ab90-2dd00c876145";
/// The cellar door was opened.
const CELLAR_OPEN: &str = "LOW_MurderTribunal_Event_TombstoneShop_OpenDoor_88043f62-c9c5-3aa1-4995-02346a6b45b7";
/// The death knight before the court.
const DEATH_KNIGHT: &str = "S_LOW_MurderTribunal_DeathKnight_c16a1ebd-4390-4309-b5d5-30df6e1333f6";
/// The way past it: let in, or the knights fallen.
const PAST_KNIGHT: Done = Done::Either(
    &Done::Flag("LOW_MurderTribunal_Event_DeathKnight_GrantedEntry_cbeb9b91-7037-97fb-de76-913f5dbb8b95"),
    &Done::Flag("LOW_MurderTribunal_State_DeathKnightsDefeated_e7cf2480-e981-45bd-80f1-740661f49ed9"),
);
/// Sarevok, judge of the tribunal.
pub(super) const SAREVOK: &str = "S_LOW_MurderTribunal_Sarevok_ae9f784a-ea64-4297-95a7-8377e85231b6";
/// Sarevok is dead.
pub(super) const SAREVOK_DEAD: &str = "LOW_MurderTribunal_Sarevok_State_Dead_e9d30711-af25-4ba9-813e-cc7c131b17b6";
/// His amulet, the temple's only key.
const AMULET: &str = "S_LOW_MurderTribunal_BhaalAmulet_Sarevok_305049b2-b725-4e84-8f47-84fac8ea51f1";
/// The doors of Bhaal's temple.
const TEMPLE_DOORS: &str = "S_LOW_BhaalTemple_MainDoors_a0774eb3-06c6-40ca-90c8-3dc14fae25f2";
/// They were opened.
const TEMPLE_OPEN: &str = "LOW_BhaalTemple_Event_OpenedMainDoor_6f6497c1-6254-46ad-a3e9-46fcd0909b83";
/// Set once Orin's captive is killed (whom she took from the party's camp).
const ORIN_KILLED_THE_CAPTIVE: &str = "LOW_BhaalTemple_State_KilledVictim_ba91f332-45d5-483c-b460-dfec2e6d87e9";
/// What is taken back in Orin's temple: the captive killed; and for the Dark Urge (nobody else has these two set) the duel lost, or its father refused.
const LOST_IN_THE_TEMPLE: &[&str] = &[ORIN_KILLED_THE_CAPTIVE, super::urge::BEATEN_BY_ORIN, super::urge::FATHER_REFUSED];
/// What is said to her for her captive's life, best first: what her own deed bears out, then the pact kept, the duel offered, and the lie last.
pub(crate) const ORIN_S_CAPTIVE: &[&str] =
    &["on sarevok's orders", "we had a deal", "you said bhaal wanted us to fight", "so let him go", "so let her go", "it's me you wanted", "on you a hundredfold", "gortash is dead"];
/// The altar her captive lies locked to.
const ALTAR: &str = "S_LOW_BhaalTemple_TempleAltar_64b08f01-5e3f-4ca2-9603-4e8c85c80e8e";
/// Its key, which she carries.
const ALTAR_KEY: &str = "S_LOW_BhaalTemple_AltarKey_c817c1c6-fd0e-41d8-9750-93dfe0e85c92";
/// The captive is off the altar, or past help (or there never was one).
const CAPTIVE_FREE: Done = Done::Either(&Done::Flag("LOW_BhaalTemple_State_VictimUnlocked_6fd6bf7c-dee2-4987-8469-ba8dacd18231"), &Done::Flag(ORIN_KILLED_THE_CAPTIVE));
/// The captive, freed, was spoken to (and goes to the camp).
const CAPTIVE_THANKS: &str = "LOW_BhaalTemple_State_SpokenToAbducteePostCombat_8dca8ba2-f2ca-44ca-b966-75ff7d839075";
/// The lever of a cell by the Iron Throne's hub, off the dock's ladder.
const THRONE_LEVER: &str = "S_IRN_TortureRoom_Lever_43ca0f6b-e3ea-4c8b-ac68-479a7f6490c4";
/// The party killed Duke Ravengard.
const DUKE_KILLED: &str = "IRN_Ravengard_State_KilledByPlayer_289b160c-1225-4b86-9cc8-ddbd00fb1ef9";
/// Set as one of the party sees him lie dead there while the Throne still stands, whoever killed him (Mizora's spiderlings did, 2026-12-22, and
/// the story went on without him). Not set where he was dead before.
const DUKE_SEEN_DEAD: &str = "GLO_Ravengard_State_SeenDeadRavengardDuringIRN_43cea123-9650-46f3-99d4-64c6d284ef1f";
/// Gortash is dead.
pub(super) const GORTASH_DEAD: Done = Done::Flag("GLO_Gortash_State_PermaDefeated_74dd56ff-7e00-42a6-a0f3-0d122f364769");
/// She was put into the cells of Wyrm's Rock over what was said at his coronation (Act3_OriginMoments_Karlach.txt), and is lost for good where nobody comes for her.
const KARLACH_JAILED: &str = "ORI_GortashConfrontation_Event_KarlachSentToPrison_f6764bce-1df3-4f81-91d0-bf986329798e";
/// His gloves, which hold his stone (what they are made from: they are made as he falls).
const GORTASH_GLOVES: &str = "MAG_Gortash_Gloves_f7d87a7a-e5aa-4bc9-ba51-4e2df3e0bae0";
/// His stone is the party's.
const GORTASH_STONE: &str = "GLO_EmperorPrelude_State_GortashStoneCollected_c608f192-c5ab-4be9-b13d-4c4ca3c6b971";
/// Orin.
const ORIN: &str = "S_GLO_Orin_bf24e0ec-a3a6-4905-bd2d-45dc8edf8101";
/// The fight in her temple has begun.
const ORIN_FIGHT: &str = "LOW_BhaalTemple_State_TempleCombatBegun_b3cf3252-a9af-47b1-9d06-8eae5a397235";
/// Orin is beaten.
const ORIN_BEATEN: Done =
    Done::Either(&Done::Flag("LOW_BhaalTemple_State_FacedOrinTemple_c770bc17-ffcd-400a-9316-b0d8f0202575"), &Done::Flag("GLO_Orin_State_PermaDefeated_c716e4d9-e6ed-445c-a710-ee4d91c67298"));
/// Her dagger, which holds her stone.
const ORIN_DAGGER: &str = "S_GLO_Orin_Bhaalist_Dagger_Netherstone_7051fd5c-d777-457e-9aaf-e007b4cbbb55";
/// The door to Wyrm's Rock's roof, and Gortash's office beyond it.
pub(super) const OFFICE_DOOR: &str = "S_WYR_WyrmRock_DoorToRoof_99cede9e-36e3-49cc-97c0-b6799d498e91";
/// The boat to the Morphic Pool: the point of no return.
const BOAT: &str = "S_END_ToMorphicPoolBoat_82964763-8581-4980-86b1-1ceeb287f43f";

/// The guard at the circus's gate, whose ghoul sniffs at each of the party, and that they let it in.
const CIRCUS_GUARD: &str = "S_WYR_Circus_EntranceGuard_63ef213e-7a72-4126-9d5f-2f7d60ee9178";
/// The circus's guard let the party in: until then its yard is trespassed on.
pub(crate) const CIRCUS_ENTERED: &str = "WYR_Circus_State_CheckpointGainedAccess_6c332552-395f-6f80-a0e7-d2450ab0812d";
/// The circus's clown: a doppelganger in the dead Dribbles's paint, who calls the host on stage and stabs (Act3_WYR_Circus.txt).
const CLOWN: &str = "S_WYR_Circus_Clown_21f541c1-e1bc-49a8-888f-d8a330c47336";
/// The clown and his own in the crowd are beaten.
const CLOWN_BEATEN: Done = Done::Either(&Done::Flag("WYR_Circus_Clown_State_Defeated_11c7036f-a818-eff0-b405-53fe0d58bbce"), &Done::Dead(CLOWN));
/// The circus's ringmaster, Lucretious.
const RINGMASTER: &str = "S_WYR_Circus_Ringmaster_c95af77b-6fc3-4c73-ac7c-087124f4b1e4";
/// She was spoken to after the fight, or the search for the real Dribbles taken on.
const RINGMASTER_TOLD: Done = Done::Either(
    &Done::Flag("WYR_Circus_Ringmaster_State_TalkedPostCombat_9534cdaf-4085-4562-b333-4081f1adef00"),
    &Done::Flag("WYR_Circus_State_GotDribblesQuest_780f6847-84a7-ff3e-f8bb-670d625c1a87"),
);
/// Ulma, who leads the Gur camped outside Rivington.
pub(crate) const ULMA: &str = "S_WYR_GurCamp_GurLeader_5e52cf9c-b673-45b7-888c-2c105eb4d890";
/// She asked for her people's children to be brought back from Cazador's palace.
const GUR_ASKED: &str = "WYR_GurCamp_State_GaveQuestToKillCazador_109ed582-3803-4e0d-9e4a-7440e4fe02d0";
/// The strange ox of the grove and of Last Light, in Rivington's barn.
pub(crate) const OX: &str = "S_GLO_DevilishOx_49eb5b4b-c6ed-4d37-8f68-97b1128b7d56";
/// The apple it turns into to be carried past the city's gate (kept in a pack until the city: never sold, sent or eaten).
const OX_APPLE: &str = "S_GLO_DevilishOx_AppleForm_2fb8359f-7fa7-4dab-8e0f-c1edef958a73";
/// It was told it would be carried in, and lies about as an apple from then on.
const OX_AGREED: &str = "WYR_DevilishOx_Event_PlayerAgreesToHelpOx_770092da-b4f4-40f5-bec8-aa9a6af0a2f4";
/// It was carried in.
const OX_IN_CITY: &str = "LOW_DevilishOx_State_HelpedPhasmToCity_d1498063-a466-4f43-8cb5-103baa46c753";
/// The postmaster of Wyrm's Crossing, whose pigeons went missing with a letter each.
const POSTMASTER: &str = "S_WYR_Posthouse_Postmaster_2217e349-33c9-4450-ada8-2bd04e2604a6";
/// The search for his letters was taken on (or refused, or done with).
const LETTERS_SOUGHT: Done = Done::Either(
    &Done::Flag("WYR_Posthouse_State_PromisePostmasterToFindLetters_0a76dd26-b8c8-3cb7-994a-99de5d3df658"),
    &Done::Either(&Done::Flag("WYR_Posthouse_State_RefusedToFindLetters_7ffc055e-7720-9eb5-bcc0-4a447aeb4c15"), &Done::Flag(LETTERS_RETURNED)),
);
/// The missing letters, in the tunnels under the Open Hand temple (never opened: an opened one loses its reward).
const LETTERS: [&str; 2] = ["S_WYR_Posthouse_MissingLetter1_86a5df5c-9863-4daf-be5a-a994e12c5030", "S_WYR_Posthouse_MissingLetter2_0565dd58-484d-4a34-8835-8493af38ef49"];
/// They were handed back.
const LETTERS_RETURNED: &str = "WYR_Posthouse_State_ReturnedMissingLettersToPostmaster_ff73207a-473a-4e13-b057-275cb717eda6";

/// The waypoint by Basilisk Gate's barracks, where the Lower City is come into: the city's camps are gone to from beside it.
const HEAPSIDE_WAYPOINT: &str = "S_LOW_Waypoint_HeapsideBarracks_1a563b67-61b2-42d0-b578-293947fdfab9";
/// The Elfsong's innkeeper, Alan Alyth (Act3b_LOW_ElfsongTavern.txt).
const ALAN: &str = "S_LOW_Elfsong_Inkeeper_81651113-d779-44e8-9d46-d49d5577453b";
/// The Elfsong's upper floor is paid for: the city's camp is the tavern from then on, and the alley never again (Act3b_Camp.txt).
const ELFSONG_RENTED: &str = "CAMP_Elfsong_PaymentDone_fd063151-f443-4b87-80bf-6a9441b2b4d7";
/// Volo, whom a mob has tied to a cart of smokepowder by the docks.
const VOLO: &str = "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa";
/// Set once Volo has come to the party's camp.
const VOLO_AT_CAMP: &str = "GLO_Volo_State_AtCamp_de1cadca-2eca-4cee-a3dc-e262bbb92277";
/// The hatch in the Elfsong's kitchen, and the stairs back up from the cellar under it.
const KITCHEN_HATCH: &str = "S_HatchtoElfsongbasement_5755d423-07b6-4dd1-845c-23eff0bdf854";
/// Those stairs.
const CELLAR_STAIRS: &str = "S_ToElfsongbasement_Stairs_b5623869-125e-446f-9c26-5acf8195986a";
/// The clasped book in Tolna's office over Sorcerous Sundries (the script's "basement lever"): its use wakes the vault's portal.
pub(super) const CLASPED_BOOK: &str = "S_LOW_SorcerousSundries_BasementLever_8f45c625-cd2e-4de3-8b2b-e3e583209b9d";
/// The portal it wakes, in the office.
pub(super) const TO_VAULT: &str = "S_SorcSundries_BasementTeleport_001_e3a08981-e43d-4a41-94dc-7af1aa378ece";
/// The Sorcerous Vault's portal back up to the office.
pub(super) const FROM_VAULT: &str = "S_SorcSundries_BasementTeleport_002_3d37e42e-52de-4f0b-8f33-19c66df5cb17";
/// The pale blue portal on the shop's first floor: the true one of the four (the others strike whoever steps in down).
pub(super) const TOWER_PORTAL: &str = "S_LOW_PortalToRamazith_74a258c4-774f-49d2-a673-1389bca439b5";
/// Lorroakan, at the top of Ramazith's Tower.
pub(super) const LORROAKAN: &str = "S_LOW_Lorroakan_a9d4b71d-b0ef-429e-8210-6dc8be986ee9";
/// The portal back from the tower to the shop.
pub(super) const TOWER_EXIT: &str = "S_LOW_PortalToShop_46d33205-1dc4-43a8-8153-3bb95bc1e3ec";
/// One of the two fishers on the docks who lost kin to the beast (Act3b_LOW_BellyOfTheBeast.txt): what they say is the quest's second
/// step, and the warehouse is entered for its third only after it (`EnteredWarehouse` fires only once `TalkedToFisherman` is set).
const FISHER: &str = "S_LOW_FisherBrother_092b641b-7cac-4fc5-81e2-ef9f21186e67";
/// The hatch into the dock warehouse's basement, inside the warehouse.
const DOCK_HATCH: &str = "S_LOW_DockHatch_74ac4192-3b5b-47b8-9c0d-3e8aa7d6eb06";
/// The quest of the waveservants' revenge in the journal.
const WAVESERVANTS: &str = "LOW_AvengeWaveservant";
/// Redhammer was met before the fisher was heard: the journal's lines of the way to him never come after it (`DB_QuestDef_State_ConditionalFlag`), however often the fisher is asked.
const KNOWS_REDHAMMER: Done = Done::Flag("LOW_BellyOfTheBeast_State_TalkedToBeastmaster_6081a34a-dd2e-7830-fe29-acc57a233c71");
/// Redhammer the Deviser, by the submersible under Flymm Cargo (Act3b_LOW_BellyOfTheBeast.txt).
const REDHAMMER: &str = "S_GLO_Beastmaster_d999308c-8a20-4c31-b9e2-f89ff3ee1cd1";
/// He will take the party down.
const SUB_READY: &str = "LOW_BellyOfTheBeast_State_SubmersibleReadyToDepart_a2ae474a-de65-4fde-b019-b1fdb6306acb";
/// The submersible at its dock.
const SUBMERSIBLE: &str = "S_LOW_DockWarehouse_SubmersiblePlaceholder_d08e1090-58b7-4130-b292-339dcf9933d7";
/// The Iron Throne is gone: the party was there and left, or the Foundry's switch took it.
pub(super) const THRONE_GONE: Done = Done::Flag("IRN_IronThrone_State_Destroyed_91795368-af06-4b56-9ac1-b78995aa9ea9");
/// The wheel that takes the submersible back up.
const SUB_WHEEL: &str = "S_IRN_SubmersibleWheel_a98df4a1-6ea9-4e56-9630-46931647f971";
/// The ladder out of it, back at the dock.
const SUB_LADDER: &str = "S_LOW_SubmersibleInteriorLadder_8b3d25e5-4fb6-4207-8f67-82b7f6de1db9";

/// The stretch, in order.
pub(super) const LINE: &[Objective] = &[
    // Act3_WYR_South.txt: the checkpoint on the way into Wyrm's Crossing. Its Steel Watcher knows whoever fought the Absolute, and
    // leaves them a cell or a fight, whatever the guard is told: so nobody speaks to either. The way goes round it, as a player
    // finds it (bg3.wiki, South Span Checkpoint): down the roots east of the Sword Coast Couriers' yard, along the cliff under the
    // bridge, a jump of four metres, and a ladder up beyond the gate, where the story counts the party let through the moment it
    // sets foot (`S_WYR_South_PassTrigger`). The ground the guards watch is kept off until then (`chart::measure::WATCHED`).
    plain("go round the South Span checkpoint by the cliff", "BGO_Main_A", Goal::Reach(CROSSING_WAYPOINT, 4.0), Done::Flag(SOUTH_PASSED)),
    // Rivington and its camps, before the bridge.
    plain("explore Rivington", "BGO_Main_A", Goal::Explore, Done::GivenUp("explore Rivington")),
    // (Every enemy left in it, for its experience.)
    plain("hunt down what is left in Rivington", "BGO_Main_A", Goal::Hunt, Done::GivenUp("hunt down what is left in Rivington")),
    // (The gith armourer, the Sharran informer's bow, the Ironhand gnomes' bombs; then the bridge's: Danthelon's gloves and cloak, the
    // alchemist, the tools: `trade::wishes`.)
    plain("buy from Rivington's traders", "BGO_Main_A", Goal::Shop(shops::RIVINGTON), Done::GivenUp("buy from Rivington's traders")),
    plain("buy from Wyrm's Crossing's traders", "BGO_Main_A", Goal::Shop(shops::WYRMS_CROSSING), Done::GivenUp("buy from Wyrm's Crossing's traders")),
    // Rivington's and the Crossing's side matters, south to north as the road goes, before the fortress (the level's
    // experience is what the Lower City's gate asks for, and most of these lapse once the party has gone on).
    // Act3_WYR_DevilishOx.txt: the ox asks to be carried into the city; agreed with, it turns into an apple in the pack.
    Objective {
        optional: true,
        prefer: &["is safe with me", "fine. i'll help you", "fine. i'll go", "i suppose so", "yes. thank you"],
        avoid: &["tear the creature", "show you incapable", "coming out of hiding", "is that a threat", "you're on your own", "attack", "homicidal"],
        ..plain("agree to carry the strange ox into the city", "BGO_Main_A", Goal::Talk(OX), Done::Either(&Done::Flag(OX_AGREED), &Done::Flag(OX_IN_CITY)))
    },
    // (The apple is not put in the pack: it lies where the ox stood. Never picked up, it lay in Rivington to the end of the story, and the ox was not among
    // the allies: the user, 2026-12-23, "where strange ox?".)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(OX_AGREED)),
        ..plain("pick up the apple the strange ox turned into", "BGO_Main_A", Goal::Take(OX_APPLE), Done::Either(&Done::Held(OX_APPLE), &Done::Flag(OX_IN_CITY)))
    },
    // Act3_WYR_GurCamp.txt: the Gur's leader asks that their children be brought back from Cazador's palace (with Astarion
    // of the party she hears him out first). Never the answers that hand him over or walk off.
    Objective {
        optional: true,
        prefer: &["cazador's lair", "isn't responsible", "see what can be done", "enlighten me"],
        avoid: &["not interested", "take him now", "annoying", "attack", "what are you going to do about it", "some rescue"],
        ..plain("hear the Gur's leader out", "BGO_Main_A", Goal::Talk(ULMA), Done::Flag(GUR_ASKED))
    },
    // Act3_WYR_Circus.txt: the gate's guard lets the party in once their ghoul has sniffed at it. (The gate opened without a word
    // leads into ground trespassed on, where every guard held the party up, and who talks badly there ends in a cell.)
    Objective { optional: true, avoid: &["attack", "leave", "another time"], ..plain("be let into the circus", "BGO_Main_A", Goal::Talk(CIRCUS_GUARD), Done::Flag(CIRCUS_ENTERED)) },
    // (Its kobold's elixirs, the ringmaster's and the sculptor's scrolls: once let in, the gate walked through no more.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(CIRCUS_ENTERED)),
        ..plain("buy from the circus's traders", "BGO_Main_A", Goal::Shop(shops::CIRCUS), Done::GivenUp("buy from the circus's traders"))
    },
    // Act3_WYR_Circus.txt: the clown asks the host on stage; what the host answers of itself brings his knife out, and the
    // fight with him and his own in the crowd (never a companion sent up in the host's stead, never the show only watched).
    Objective {
        optional: true,
        rested: true,
        prefer: &["my courage", "unique about my", "blood-blessing", "attack."],
        avoid: &["simply watch", "get on with it", "i'm good", "go on,", "care to make", "tell the one", "job for the blade"],
        focus: &[CLOWN],
        ..plain("go on stage for the circus's clown", "BGO_Main_A", Goal::Talk(CLOWN), CLOWN_BEATEN)
    },
    Objective {
        optional: true,
        prefer: &["impersonator", "should have been here", "look for dribbles", "you should be worried"],
        avoid: &["rare treat", "expensive", "leave"],
        ..plain("tell the ringmaster of her clown", "BGO_Main_A", Goal::Talk(RINGMASTER), RINGMASTER_TOLD)
    },
    // Act3_WYR_Posthouse.txt: the postmaster's missing letters lie in the tunnels under the Open Hand temple (the exploring
    // and the hunt go there); taken unopened, they are handed back for his reward.
    Objective {
        optional: true,
        prefer: &["happy to take a look", "track down your letter", "delivery not guaranteed"],
        avoid: &["bigger problems", "expenses paid", "leave"],
        ..plain("take on the search for the postmaster's letters", "BGO_Main_A", Goal::Talk(POSTMASTER), LETTERS_SOUGHT)
    },
    Objective { optional: true, ..plain("take the first of the missing letters", "BGO_Main_A", Goal::Take(LETTERS[0]), Done::Either(&Done::Held(LETTERS[0]), &Done::Flag(LETTERS_RETURNED))) },
    Objective { optional: true, ..plain("take the second of the missing letters", "BGO_Main_A", Goal::Take(LETTERS[1]), Done::Either(&Done::Held(LETTERS[1]), &Done::Flag(LETTERS_RETURNED))) },
    Objective {
        optional: true,
        prefer: &["fair enough. here you go", "graciously accept", "is this the letter", "didn't read it"],
        avoid: &["interesting reading", "be a shame", "fees have gone up", "hang on to them", "keeping the letter", "give me everything", "meddling"],
        ..plain("hand the postmaster his letters", "BGO_Main_A", Goal::Talk(POSTMASTER), Done::Either(&Done::Flag(LETTERS_RETURNED), &Done::Both(&Done::Lacks(LETTERS[0]), &Done::Lacks(LETTERS[1]))))
    },
    // Act3_WYR_WyrmRock.txt: the drawbridge is lowered after the Steel Watcher's invitation, or by its guard. She lets in who
    // shows a pass, without a roll; talked to without one, her rolls are of 30, and once lost she only ever says no (the party
    // stood before her for minutes, asking again and again). The nearest pass lies upstairs in Sharess' Caress, off the street
    // to the bridge: the Flaming Fist in that room turns into a mind flayer before the party, and is fought.
    Objective {
        optional: true,
        rested: true,
        avoid: &["leave", "attack"],
        ..plain("take the coronation pass from the bath in Sharess' Caress", "BGO_Main_A", Goal::Take(CORONATION_PASS), Done::Either(&Done::Held(CORONATION_PASS), &Done::Flag(BRIDGE_PASSED)))
    },
    plain("come to Wyrm's Rock's drawbridge", "BGO_Main_A", Goal::Reach(BRIDGE_GUARD, 4.0), Done::Either(&Done::Flag(BRIDGE_PASSED), &Done::Near(BRIDGE_GUARD, 5.0))),
    Objective {
        prefer: &["invited", "invitation", "urgent dispatch", "needs me in the lower city", "pass", "gortash"],
        avoid: &["attack", "kill"],
        ..plain("have the drawbridge lowered", "BGO_Main_A", Goal::Talk(BRIDGE_GUARD), BRIDGE_DOWN)
    },
    // Act3_WYR_KillDirectorGortash.txt: the ceremony starts as the audience hall's folk see the party. His alliance is
    // taken (nothing makes it binding); a blow there fights the whole hall.
    Objective {
        prefer: super::city::road::CIVIL,
        avoid: super::city::road::ALARMING,
        undo: &[ALERT, KARLACH_JAILED],
        ..plain("see Gortash crowned", "BGO_Main_A", Goal::Reach(GORTASH, 5.0), Done::Either(&Done::Flag(CROWNED), &Done::Either(&Done::Flag(GORTASH_MET), &Done::Flag(ORIN_STONE))))
    },
    // (The fortress's armoury, while the Fist are at peace with the party.)
    Objective {
        optional: true,
        ..plain("buy from Wyrm's Rock's quartermaster", "BGO_Main_A", Goal::Shop(shops::WYRMS_ROCK), Done::Either(&Done::GivenUp("buy from Wyrm's Rock's quartermaster"), &Done::Flag(ALERT)))
    },
    // (The fortress at peace now, its prison and the wyrm's halls under it are walked into: `areas::AFTER`.)
    plain("look into what is left of Wyrm's Crossing", "BGO_Main_A", Goal::Explore, Done::GivenUp("look into what is left of Wyrm's Crossing")),
    // (And the two areas by their rows of the game's table, "9 WYR_WyrmsCrossing ... BGO_Main_A ... Wyrm's Crossing" and "9 WYR_WyrmsRock ... Wyrm's
    // Rock Fortress", each walked in full and cleared of the party's enemies: the user, 2026-12-20, "make sure that the bot fully code this to
    // explore everything there kill all enemies there". The passes walk to their own area's ground alone, `explore::focus`, the ground the
    // story watches for trespassers left out as in every pass; the hunts take those the game counts the party's enemies there, and none of
    // the Fist at peace with it: a blow at them is the fortress turned on the party, and a cell.)
    plain(CROSSING_WALK, "BGO_Main_A", Goal::Explore, Done::GivenUp(CROSSING_WALK)),
    Objective { optional: true, ground: Ground::In(&["WYR_WyrmsCrossing"]), ..plain(CROSSING_HUNT, "BGO_Main_A", Goal::Hunt, Done::GivenUp(CROSSING_HUNT)) },
    plain(ROCK_WALK, "BGO_Main_A", Goal::Explore, Done::Either(&Done::GivenUp(ROCK_WALK), &Done::Flag(ALERT))),
    Objective { optional: true, ground: Ground::In(&["WYR_WyrmsRock"]), ..plain(ROCK_HUNT, "BGO_Main_A", Goal::Hunt, Done::Either(&Done::GivenUp(ROCK_HUNT), &Done::Flag(ALERT))) },
    // Act3_WYR_Danthelon.txt, Act3_WYR_Danthelon_Jah.txt: Jaheira's Harpers wait in the cellar of Danthelon's Dancing Axe, three of the four
    // doppelgangers that killed and replaced them; only Geraldus is true. Danthelon gives the key to Jaheira's company ("Here's the key."),
    // the party goes down with her, and the false Harpers' talk ends in the fight ("Strike while Jaheira has them distracted."): four
    // assassins of level 8, worth some 800 experience to a party of level 9, all of it before the Lower City (bg3.wiki, Danthelon's Dancing
    // Axe: the back door's lock is never picked, or the meeting never happens). The user, 2026-12-21: "still level 9.... surely have more
    // places quests etc to earn that extra bit of exp fix it". Talking of the Harpers there also keeps her of the company at the crossing.
    Objective {
        optional: true,
        with: &[JAHEIRA],
        prefer: &["elsewhere, but she trusts me", "that's none of your concern", "jaheira sent me", "jaheira's right. business first", "negotiations"],
        avoid: &["trade", "wares", "stock", "selling", "let's see what you have"],
        ..plain("ask Danthelon for the key to the Harpers' cellar", "BGO_Main_A", Goal::Talk(DANTHELON), AXE_KEY_HAD)
    },
    Objective {
        optional: true,
        needs: Some(&AXE_KEY_HAD),
        with: &[JAHEIRA],
        rested: true,
        prefer: &["strike while jaheira has them distracted", "strike before the doppelgangers do", "remain silent and wait for jaheira's signal", "geraldus is the only harper here", "and you are"],
        avoid: &["i come in her stead", "you can report to me", "flirt with your harpers"],
        focus: AXE_ASSASSINS,
        guard: &[REAL_HARPER],
        ..plain("unmask the false Harpers in Danthelon's cellar", "BGO_Main_A", Goal::Reach(REAL_HARPER, 4.0), AXE_ASSASSINS_DEAD)
    },
];

/// The crossing into the Lower City and the act's line beyond it. (Rivington's own quests are laid between [`LINE`] and this, in the main
/// line: they are done before the crossing, the experience they give with them. Laid after it, they waited for the journey back over
/// the bridge, and the party stood about at level 9 with every one of them open, 2026-12-21.)
pub(super) const ACROSS: &[Objective] = &[
    super::waypoints::RIVINGTON,
    super::waypoints::SOUTH_SPAN,
    // (Wyrm's Rock's is gone to from its north side, once the party is back from the city: `allies::florrick`.)
    grow!("grow to level 10 for the Lower City", "BGO_Main_A", 10),
    // (GLO_Companion_Jaheira.txt: at the party's first arrival in the Lower City, Jaheira, of the company but never recruited for good, out of the
    // party and never told of the Harpers at Danthelon's Dancing Axe, leaves the company for good and lies dead in the sewers by Minsc's hideout,
    // the "Stone Lord" whose recruiting needs her; she waited in camp as the party crossed, 2026-12-21, and Minsc was never had either. The user:
    // "these 2 companions are not in camp help do code fix". So the city is gone into with her in the party; without her in camp (another run's
    // company) this is given up and the crossing below is made as it is. Done for good once made: her leaving is the first arrival's alone.)
    Objective {
        needs: Some(&TEN_FOR_THE_CITY),
        optional: true,
        once: true,
        with: &[JAHEIRA],
        ..plain("go on into the Lower City with Jaheira", "BGO_Main_A", Goal::Use(TO_LOWER_CITY), Done::Either(&Done::LeftLevel("BGO_Main_A"), &Done::Either(&Done::Flag(ORIN_STONE), &JAHEIRA_STAYS)))
    },
    Objective { needs: Some(&TEN_FOR_THE_CITY), ..plain("go on into the Lower City", "BGO_Main_A", Goal::Use(TO_LOWER_CITY), Done::Either(&Done::LeftLevel("BGO_Main_A"), &Done::Flag(ORIN_STONE))) },
    // Act3b_Camp.txt: the city's camp is the alley by the water until the Elfsong's upper floor is rented, and never again after:
    // both are camped in, in that order. (The rent is 200 gold; each answer that haggles is a roll that makes it 300.)
    Objective { optional: true, ..plain("camp in the Lower City's alley", "CTY_Main_A", Goal::Camp(HEAPSIDE_WAYPOINT), Done::Either(&Done::SetFoot("CMP_Slums"), &Done::Flag(ELFSONG_RENTED))) },
];

/// The Elfsong tavern and the docks, once the first nights in the city's own camp are had (`urge::TOWN`: the night Karlach is taken out on asks for a barkeeper of the
/// Elfsong who can talk, so nothing is stirred up in that house before it).
pub(super) const ELFSONG: &[Objective] = &[
    Objective {
        optional: true,
        prefer: &["here's the money", "fair point", "a room", "room for"],
        avoid: &["really?", "murder scene", "protect it", "dirt", "grime", "for free", "guild", "cut the price", "rubble", "elminster", "attack"],
        ..plain("rent the Elfsong's upper floor", "CTY_Main_A", Goal::Talk(ALAN), Done::Either(&Done::Flag(ELFSONG_RENTED), &Done::GivenUp("camp in the Lower City's alley")))
    },
    Objective {
        optional: true,
        ..plain("camp on the Elfsong's upper floor", "CTY_Main_A", Goal::Camp(HEAPSIDE_WAYPOINT), Done::Either(&Done::SetFoot("CMP_CTY_Elfsong"), &Done::Unset(ELFSONG_RENTED)))
    },
    // Act3b_LOW_ElfsongTavern.txt: the cellar under the kitchen, and its rats (the wine cask is opened later: githyanki wait
    // behind it).
    Objective { optional: true, ..plain("go down into the Elfsong's cellar", "CTY_Main_A", Goal::Use(KITCHEN_HATCH), Done::SetFoot("CTY_ElfsongBasement")) },
    Objective { optional: true, passage: true, ..plain("come back up from the Elfsong's cellar", "CTY_Main_A", Goal::Use(CELLAR_STAIRS), Done::Far(CELLAR_STAIRS, 150.0)) },
    // Act3b_LOW_VoloFate.txt: the mob about Volo's cart is talked to as it sees the party; however the talk ends, the agitator's torch
    // sets the trail to the powder alight, and Volo is untied in the fight (`combat::plans::captives`), then spoken to.
    Objective {
        optional: true,
        rested: true,
        prefer: &["done no harm", "ready your weapon"],
        avoid: &["go ahead", "burn him", "guilty", "leave"],
        ..plain("free Volo from the mob at the docks", "CTY_Main_A", Goal::Talk(VOLO), Done::Either(&Done::Flag(VOLO_AT_CAMP), &Done::Dead(VOLO)))
    },
];

/// The Lower City from its shops on, once the parasites that lie ready in it are gathered ([`super::tadpoles::LINE`]).
pub(super) const SHOPS_ON: &[Objective] = &[
    // (The city's shops on coming to it: Sorcerous Sundries' gear is sold only until Lorroakan is met in his tower, Carrion's until his
    // jars are broken, and what the party wears is for the city's fights.)
    // (Only with gold for it: twelve shops were gone round with 575 gold for two potions, and the party was off to the thirteenth, 825 m away, with 60, 2026-12-25. Put off, the round is
    // gone on with where it was left once the purse is filled again.)
    // (And once the party is of the eleventh level: a round of twelve shops, none of which pays in experience. Nor with a purse that buys nothing over what is kept back for the road: with 1188
    // gold in it the party set out from shop to shop for a handful of potions, 2026-12-29: "still a lot of back and forth".)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Purse(1_500, 300), &Done::PartyLevel(11))),
        ..plain("buy from the Lower City's shops", "CTY_Main_A", Goal::Shop(shops::LOWER_CITY), Done::GivenUp("buy from the Lower City's shops"))
    },
    // What pays at level 10 and no hunt comes to: each begins with a talk, or lies behind a hidden door. (The hunts had found nothing more
    // the party could walk to, and it went on to the undercity two levels short, 2026-12-16. The answers are the dialogues' own.)
    // Act3b_LOW_KurwinCoffin.txt: told of Nina, the Mortarch goes to her and talks her out of it: no roll, and no fight.
    Objective {
        optional: true,
        prefer: &["magic isn't a game"],
        avoid: &["scroll", "focus your power", "raise undead", "teach", "keep trying", "instinct"],
        ..plain("hear what Nina Dortmell is at in the graveyard", "CTY_Main_A", Goal::Talk(NINA), Done::Either(&Done::On(NINA_MET, HOST), &NINA_SETTLED))
    },
    Objective {
        optional: true,
        prefer: &["trying to perform necromancy", "i'm good"],
        ..plain("tell the Mortarch of Nina", "CTY_Main_A", Goal::Talk(MORTARCH), Done::Either(&Done::On(MORTARCH_TOLD, MORTARCH), &NINA_SETTLED))
    },
    Objective {
        optional: true,
        prefer: &["she's right", "simply listen", "i'm good"],
        avoid: &["decade", "join him"],
        ..plain("hear the Mortarch and Nina out", "CTY_Main_A", Goal::Talk(MORTARCH), NINA_SETTLED)
    },
    // bg3.wiki/wiki/Crimson_Draughts, /Peartree%27s_Home: two houses nailed shut, each over a cellar that is an area of its own. The street's
    // patrols call it a crime where they see it done.
    Objective { optional: true, unwatched: true, ..plain("break the boards of Crimson Draughts", "CTY_Main_A", Goal::Attack(DRAUGHTS_BOARDS[0]), DRAUGHTS_OPEN) },
    Objective { optional: true, unwatched: true, ..plain("break the other boards of Crimson Draughts", "CTY_Main_A", Goal::Attack(DRAUGHTS_BOARDS[1]), DRAUGHTS_OPEN) },
    Objective { optional: true, unwatched: true, ..plain("break the boards of Peartree's house", "CTY_Main_A", Goal::Attack(PEARTREE_BOARDS), Done::Destroyed(PEARTREE_BOARDS)) },
    // bg3.wiki/wiki/Act_Three/Inspiration: a point for the Sage, a conversation away (the cellar's two Steel Watchers are dead).
    Objective {
        optional: true,
        prefer: &["sounds good", "how do we do that", "get on with finding"],
        avoid: &["force the", "reach inside", "wrench", "flick of the wrist", "meddle"],
        ..plain("meet the gremlin in the Baldur's Mouth's press", "CTY_Main_A", Goal::Use(PRESS), Done::Either(&Done::Flag(GREMLIN_MET), &Done::Flag(PRESS_JAMMED)))
    },
    // Act3b_LOW_Park.txt: they show themselves as the party comes by the fountain, and turn on it whatever is said.
    Objective {
        optional: true,
        rested: true,
        prefer: &["protect them from you", "no one but myself"],
        avoid: &["join", "go ahead"],
        focus: &["Bhaal_Leader_ecb818a4", "S_LOW_Park_BhaalAssassin01", "S_LOW_Park_BhaalAssassin02", "S_LOW_Park_BhaalAssassin04"],
        ..plain(
            "walk into the Bhaalists' ambush in Bloomridge Park",
            "CTY_Main_A",
            Goal::Reach(CLOTILDE, 4.0),
            Done::Both(&Done::Dead(CLOTILDE), &Done::Both(&Done::Dead(PARK_ASSASSINS[0]), &Done::Dead(PARK_ASSASSINS[1]))),
        )
    },
    // Act3b_LOW_ElfsongTavern.txt: the gate masters on the raised ends call one ally a turn each, three at most, and do not fight
    // themselves: the fighters fall first, and each who comes is paid for.
    Objective { optional: true, rested: true, ..plain("open the Elfsong's wine cask", "CTY_Main_A", Goal::UseOnce(CASK_BUTTON), Done::Either(&Done::Opened(CASK), &Done::Flag(GITH_BEATEN))) },
    Objective {
        optional: true,
        prefer: &["orpheus lives", "true prince", "die trying", "fought stronger", "how did you know", "attack"],
        focus: &["GithyankiShield_Gish", "GithyankiShield_Ranger", "GithyankiShield_Paladin"],
        ..plain("fight the githyanki behind the Elfsong's wine cask", "CTY_Main_A", Goal::Reach(HARRAK, 8.0), Done::Flag(GITH_BEATEN))
    },
    // Act3b_LOW_CountingHouse.txt: below its stairs the Counting House's guards draw on whoever comes without a pass, seventeen of them, and
    // the explorer walked the party in among them on its way to the vaults (it fell, 2026-12-16). The clerk gives one who gets him
    // to say what ails him, and offers to see to it, a pass; each of the two guards is shown it (bg3.wiki/wiki/Bloris_Meadhoney).
    Objective {
        optional: true,
        prefer: &[
            "remind me again where",
            "let me down into your vault",
            "shout your worries out",
            "let me help",
            "tell me what's going on",
            "body language says otherwise",
            "is everything all right",
            "are you well",
        ],
        avoid: &["open an account", "robbery", "nine-fingers", "probe his thoughts", "leave"],
        ..plain("win a pass to the Counting House's vaults", "CTY_Main_A", Goal::Talk(HEAD_CLERK), Done::Either(&Done::Either(&Done::Flag(VAULT_PASS), &Done::Flag(BANK_STAIRS)), &BANK_AT_WAR))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(VAULT_PASS)),
        prefer: &["here it is"],
        ..plain("show the pass at the Counting House's stairs", "CTY_Main_A", Goal::Talk(BANK_GUARDS[0]), Done::Either(&Done::Flag(BANK_STAIRS), &BANK_AT_WAR))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(BANK_STAIRS)),
        prefer: &["here you are", "just before me", "just showed it to you"],
        ..plain("show the pass before the Counting House's vaults", "CTY_Main_A", Goal::Talk(BANK_GUARDS[1]), Done::Either(&Done::Flag(BANK_VAULTS), &Done::Dead(BANK_GUARDS[1])))
    },
    // (A foot on one of the checkpoint's four plates shuts its gates and lets gas in between them, until the button in the guards' room
    // behind it is pressed: whoever stands on that side of the gates presses it.)
    Objective {
        optional: true,
        held: true,
        alone: true,
        anyone: true,
        ..plain("open the gates of the Counting House's checkpoint", "CTY_Main_A", Goal::Use(BANK_BUTTON), Done::Either(&Done::Flag(BANK_TRAP_OFF), &Done::Unset(BANK_TRAP_SPRUNG)))
    },
    // (Where the bank has drawn on the party already, its guards strike at sight and no pass helps: they are met on purpose, rested, and
    // not on the way to somewhere else: fifteen of the ninth level and two Steel Watchers, who burst where they fall.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&BANK_AT_WAR),
        ..plain("beat the guards of the Counting House's vaults", "CTY_Main_A", Goal::Attack(BANK_GUARDS[1]), Done::Either(&Done::Flag(BANK_VAULTS), &Done::Dead(BANK_GUARDS[1])))
    },
];

/// The murders and the court of those behind them. (Before the exploring, like [`SEWERS`] and Minsc's rescue: they pay, and a cellar looked into does not. The
/// party made two thousand of the seven it was short of the twelfth level by in half an hour of cellars three hundred metres apart, 2026-12-22, the user: "roaming
/// around not getting much exp fix it".)
pub const TRIBUNAL: &[Objective] = &[
    // Act3b_LOW_SerialKiller_*.txt, Act3b_LOW_MurderTribunal.txt: the cellar door under the tombstone shop is the story's
    // to lock (no pick opens it) and asks the word of passage, known only from Orin's note in the pack of her killer
    // Dolor: he is found out at Cora Highberry's wine festival (her drink is poisoned), struck down, and the note taken
    // from his body and read. The festival is a plain one, and Cora asks for a gift to her orphans and no more, until the
    // murderers' list of targets was read (Act3_GEN_SerialKiller.txt, Act3b_LOW_SerialKiller_HighberrysHouse.txt): the party that
    // left the Open Hand's murders unsolved had none, and asked her the same eighteen times over (2026-12-15).
    Objective { optional: true, ..plain("take the murderers' list from Rainforest's home", "CTY_Main_A", Goal::Take(RAINFOREST_LIST), ON_THE_MURDERS) },
    // (One of the two must be had, or Cora asks for a gift for ever, Dolor never comes, and his note, the way to the tribunal and on to Orin, is never found:
    // both were left as side matters for a shut door in the way, 2026-12-24.)
    plain("take the murderers' list from Peartree's house", "CTY_Main_A", Goal::Take(PEARTREE_LIST), ON_THE_MURDERS),
    Objective {
        prefer: &["wine is poisonous", "your life is in danger", "poison", "drink first", "attack the poisoner", "murderer"],
        avoid: &["love a glass", "bottoms up", "cheers", "drink up"],
        focus: &[DOLOR],
        // (She fell to the four doppelgangers about her, the party fighting beside her, 2026-12-28.)
        guard: &[CORA],
        ..plain("warn Cora Highberry of the poisoner at her festival", "CTY_Main_A", Goal::Talk(CORA), Done::Either(&DOLOR_DONE_WITH, &Done::Flag(DOLOR_AT_FIGARO)))
    },
    // Act3b_LOW_SerialKiller_FigarosCosmeticShop.txt: the one who pours her wine may be a doppelganger, and Dolor himself gone
    // on to the next of his list; the door to the back of the shop starts his scene, and the fight comes after it. (Cora had
    // given her thanks, and was talked to every seven seconds all the same, for him to die, 2026-12-16.)
    Objective {
        prefer: &["attack", "stop", "step out"],
        avoid: &["leave"],
        focus: &[DOLOR],
        rested: true,
        ..plain("stop Dolor at the Facemaker's Boutique", "CTY_Main_A", Goal::Attack(DOLOR), Done::Either(&DOLOR_DONE_WITH, &Done::Unset(DOLOR_AT_FIGARO)))
    },
    // (Taken from his body only: while he lives, it is his.)
    plain("take Orin's note from Dolor", "CTY_Main_A", Goal::Take(ORIN_NOTE), Done::Either(&Done::Flag(KNOWS_WORD), &Done::Either(&Done::Flag(CELLAR_OPEN), &Done::Unset(DOLOR_DEAD)))),
    // Act3b_LOW_MurderTribunal.txt: the tombstone shop's painting bars the button that opens the way down; the cellar
    // door asks the word of passage ("Sicarius").
    plain("take down the tombstone shop's painting", "CTY_Main_A", Goal::Take(PAINTING), Done::Either(&Done::Held(PAINTING), &Done::Flag(CELLAR_OPEN))),
    // (Pressed once, and seen out: the script answers one press, and what the press finishes is what lets the cellar door be used at all
    // (`SetCanInteract` on it): the next objective's order, given while the host still walked to the button, called it off, and the host
    // stood at a door that answered to nothing for ten minutes, 2026-12-21. Not done by standing near the door, as it was: the host was.)
    plain("press the button behind the painting", "CTY_Main_A", Goal::UseOnce(BOOKCASE_BUTTON), Done::Flag(CELLAR_OPEN)),
    Objective { prefer: &["sicarius"], ..plain("give the cellar door the word of passage", "CTY_Main_A", Goal::Use(CELLAR_DOOR), Done::Flag(CELLAR_OPEN)) },
    grow!("grow to level 11 for the Murder Tribunal", "CTY_Main_A", 11),
    Objective {
        needs: Some(&grown!("grow to level 11 for the Murder Tribunal", 11)),
        // (Only a victim's hand lets the party in; "Let me pass." starts the fight. Fought instead, the courtroom's door
        // stays locked: it is picked, or opened with the key from the crypt.)
        prefer: &["victim's hand", "hand", "murder", "trial", "enter"],
        rested: true,
        ..plain("get past the death knight", "CTY_Main_A", Goal::Reach(DEATH_KNIGHT, 4.0), Done::Either(&PAST_KNIGHT, &Done::Flag(SAREVOK_DEAD)))
    },
    // His death frees the death knights' hold and weakens the ghosts of the court: he is struck first.
    Objective {
        // (Not "no", which is part of "know"; never the answers that offer him one of the party.)
        prefer: &["attack", "refuse", "never"],
        avoid: &["offering"],
        focus: &[SAREVOK],
        rested: true,
        ..plain("kill Sarevok at the Murder Tribunal", "CTY_Main_A", Goal::Attack(SAREVOK), Done::Flag(SAREVOK_DEAD))
    },
    plain("take Sarevok's amulet", "CTY_Main_A", Goal::Take(AMULET), Done::Either(&Done::Held(AMULET), &Done::Flag(TEMPLE_OPEN))),
];

/// What pays in the sewers.
pub const SEWERS: &[Objective] = &[
    // What pays at level 11, in the sewers (each waits for the level its area has, `areas::waits`).
    // Act3b_LOW_SewerBoosters.txt: one answer that he believes lets the party pass, and pays for him and all his grease.
    Objective {
        optional: true,
        rested: true,
        guided: true,
        prefer: &["not with the absolute", "say a prayer", "i'm not a cultist", "no need for violence"],
        avoid: &["attack", "flame is bigger", "real magic", "aboleth"],
        focus: &["S_LOW_FireWizard", "S_LOW_GreaseElemental"],
        ..plain("talk Aelis Siryasius down in the sewers", "CTY_Main_A", Goal::Reach(AELIS, 6.0), Done::Either(&Done::Flag(AELIS_CALM), &Done::Dead(AELIS)))
    },
    Objective {
        optional: true,
        rested: true,
        prefer: &["free them from your tyranny"],
        avoid: &["attack the refugees", "carry on without me"],
        focus: &["S_LOW_Bhaalist02", "S_LOW_Bhaalist03", "S_LOW_Bhaalist04"],
        ..plain("stop the Bhaalists who shoot at refugees", "CTY_Main_A", Goal::Reach(BLYTHE, 6.0), Done::Either(&Done::Flag(SHOOTERS_BEATEN), &Done::Dead(BLYTHE)))
    },
    Objective {
        optional: true,
        rested: true,
        focus: &["S_LOW_MinscHideout_SluiceGuard"],
        ..plain("fight the guards of the sluice gate", "CTY_Main_A", Goal::Reach(SLUICE_GUARDS[0], 6.0), Done::Both(&Done::Dead(SLUICE_GUARDS[0]), &Done::Dead(SLUICE_GUARDS[1])))
    },
];

/// The party has the last level there is: nothing is gained any more by hunting.
const FULL_GROWN: Done = Done::Level(12);

/// The rest of the story: the Lower City, what lies under it, and the brain.
pub const LAST: &[Objective] = &[
    // The Lower City, before the story goes under it: all of it, whatever the party's level ("make sure every single map in all acts are fully explored", the user, 2026-12-27; only the
    // hunt ends with the twelfth, when there is no experience left to be had). (With Astarion: its cellars lie behind locks of 20, which he opens and the host,
    // with 1 to the roll, does not: four of them were owed still when all else in the city was done, 2026-12-17.)
    Objective { with: &[ASTARION], ..plain("explore the Lower City", "CTY_Main_A", Goal::Explore, Done::GivenUp("explore the Lower City")) },
    // (Every enemy left in it, for its experience.)
    plain("hunt down what is left in the Lower City", "CTY_Main_A", Goal::Hunt, Done::Either(&FULL_GROWN, &Done::GivenUp("hunt down what is left in the Lower City"))),
    // (What lies at level 11 is walked into as the level is had: the sewers, the Mermaid's cellar, the cloister, the vaults.)
    Objective { with: &[ASTARION], ..plain("look into the Lower City's depths", "CTY_Main_A", Goal::Explore, Done::GivenUp("look into the Lower City's depths")) },
    // Act3b_LOW_HouseOfGrief.txt: with Shadowheart along nothing is paid and nothing rolled for; her likeness speaks to Shadowheart on the
    // bench, and the wall opens. Below all of the cloister fight for Viconia, twenty of them: the last of the level's deeds.
    Objective {
        optional: true,
        rested: true,
        prefer: &["let us pass", "remain silent", "say nothing"],
        avoid: &["we should leave", "attack"],
        ..plain("ask leave at the House of Grief", "CTY_Main_A", Goal::Talk(MIRIE), Done::Either(&Done::Flag(GRIEF_LEAVE), &Done::Either(&Done::Opened(GRIEF_WALL), &IN_CLOISTER)))
    },
    Objective {
        optional: true,
        prefer: &["go ahead", "remain silent"],
        avoid: &["keep back", "attack"],
        ..plain("sit down in the Mapping Room", "CTY_Main_A", Goal::Use(GRIEF_BENCH), Done::Either(&Done::Opened(GRIEF_WALL), &IN_CLOISTER))
    },
    // (The cloister is gone down into with the fight to be fought: Viconia speaks as she sees the party, and the rest follows.)
    Objective {
        optional: true,
        // (A long rest first, and the death ward and a helper laid on before the stairs: the hall below is the party's hardest fight so far.)
        rested: true,
        needs: Some(&grown!("grow to level 12 for Bhaal's temple", 12)),
        ..plain("go down into the Cloister of Sombre Embrace", "CTY_Main_A", Goal::Use(TO_CLOISTER), IN_CLOISTER)
    },
    Objective {
        optional: true,
        prefer: &["nothing to prove", "never.", "kill viconia", "kill her", "heard enough"],
        avoid: &["all yours", "a mistake", "let her go", "vanish"],
        focus: &["S_LOW_GrottoCheckpointGuard", "S_LOW_ViconiaCultist_000", "S_LOW_OptionalCultist", "S_LOW_GrottoSentry"],
        undo: &[SOLD],
        with: &[SHADOWHEART],
        rested: true,
        // (The fight is begun by Viconia's word, at the hall's door, and every cultist of the hall turns on the party at once. It is fought from the
        // corridor behind the round door, a one-wide way of forty metres, the foes coming through to it a few at a time: bg3.wiki "Viconia DeVir/Combat".)
        stage: Some(CLOISTER_STAGE),
        // (Not before the twelfth level: the cloister's two dozen, the Justiciar and Viconia herself at the eleventh took the whole party
        // down in five minutes, 2026-12-21. Experience is had elsewhere first, and the potions, scrolls and grenades are bought.)
        needs: Some(&Done::Both(&IN_CLOISTER, &grown!("grow to level 12 for Bhaal's temple", 12))),
        ..plain("fight Viconia for Shadowheart", "CTY_Main_A", Goal::Reach(VICONIA, 8.0), VICONIA_DONE)
    },
    // Act3b_LOW_SharGrotto.txt, bg3.wiki "Daughter of Darkness": behind Viconia's hall lies the Threshold of Loss (locked, no blow
    // breaks it) and behind that her parents, alive. Left to herself she sets them free by their deaths; a word for them (Religion or
    // Persuasion, 20) has her save them, and both come to the camp. One roll: lost, it is taken back. (The party won the hall and
    // left without opening the door, 2026-12-16.)
    Objective {
        optional: true,
        guided: true,
        // (The door's lock asks for 30, and its key is in no game since the seventh patch (bg3.wiki "Silver Key (Chamber of Loss)"): Astarion never rolls under ten.
        // Karlach, with 1 to a roll, broke six sets of tools on it, 2026-12-25.)
        with: &[SHADOWHEART, ASTARION],
        // (The last of each is Shadowheart's own, who is asked nothing by anybody but them: with a plain "Goodbye." she let them die, 2026-12-30.)
        prefer: &["do not lose your parents", "not again", "save them", "save your parents", "should save", "not giving up on you", "here to save you", "ignore shar"],
        avoid: &["do as your father", "as he asks", "let them go", "set them free", "free yourself", "your choice", "up to you", "attack", "kill", "goodbye", "end their suffering"],
        undo: &[PARENTS_DEAD, PARENTS_FELLED],
        needs: Some(&VICONIA_DONE),
        ..plain("free Shadowheart's parents from the Chamber of Loss", "CTY_Main_A", Goal::Talk(HER_FATHER), Done::Either(&Done::Flag(PARENTS_DONE), &Done::Dead(HER_FATHER)))
    },
    // (Nocturne's room lies beyond Viconia's hall, and no walk there passes its guards in peace: she is met, and sells, once the hall is won and the parents are free.)
    super::undone::friend::REUNION,
    Objective {
        optional: true,
        needs: Some(&IN_CLOISTER),
        ..plain("buy from Nocturne in the cloister", "CTY_Main_A", Goal::Shop(shops::CLOISTER), Done::GivenUp("buy from Nocturne in the cloister"))
    },
    // Act3b_LOW_BhaalTemple.txt: Orin speaks as she sees the party; the fight follows. Her chanting reapers make her
    // unstoppable while they chant.
    grow!("grow to level 12 for Bhaal's temple", "CTY_Main_A", 12),
    // (Not before: the undercity about its doors is held by patrols of seven and more, of level 12. Gone to straight from the
    // tribunal at level 10, the party was cut down there, 2026-12-16.)
    Objective {
        needs: Some(&grown!("grow to level 12 for Bhaal's temple", 12)),
        prefer: &["amulet", "slaughtered the murder tribunal"],
        rested: true,
        ..plain("open Bhaal's temple with the amulet", "CTY_Main_A", Goal::Use(TEMPLE_DOORS), Done::Flag(TEMPLE_OPEN))
    },
    // Act3b_LOW_SorcerousSundries.txt: the blue portal on the shop's first floor is the tower's own; its master is only talked to
    // (nothing he is told binds the party, and only the Nightsong sent to him makes a fight of it).
    Objective {
        optional: true,
        prefer: &["know where", "bring her", "find her", "leave"],
        avoid: &["attack", "never", "dead", "shadowfell", "kill"],
        ..plain("step into Ramazith's Tower", "CTY_Main_A", Goal::Use(TOWER_PORTAL), Done::Either(&Done::SetFoot("CTY_Ramazith"), &Done::Near(LORROAKAN, 60.0)))
    },
    Objective { optional: true, passage: true, ..plain("leave Ramazith's Tower", "CTY_Main_A", Goal::Use(TOWER_EXIT), Done::Far(LORROAKAN, 200.0)) },
    Objective {
        needs: Some(&grown!("grow to level 12 for Bhaal's temple", 12)),
        rested: true,
        // (LOW_BhaalTemple_Orin: each answer about her captive is a roll of 25 but the one that gives him up, which was said for want of a roll, and she cut
        // Halsin's throat, 2026-12-25.)
        prefer: ORIN_S_CAPTIVE,
        avoid: &["fate is of no interest", "i won't stop you"],
        undo: LOST_IN_THE_TEMPLE,
        ..plain("go to Orin in her temple", "CTY_Main_A", Goal::Reach(ORIN, 5.0), Done::Either(&Done::Flag(ORIN_FIGHT), &ORIN_BEATEN))
    },
    Objective { focus: &[ORIN], undo: LOST_IN_THE_TEMPLE, ..plain("kill Orin", "CTY_Main_A", Goal::Attack(ORIN), ORIN_BEATEN) },
    plain("take Orin's stone", "CTY_Main_A", Goal::Take(ORIN_DAGGER), Done::Flag(ORIN_STONE)),
    // Act3b_LOW_BhaalTemple.txt: the last of the party to walk out of the temple while the altar is still locked has the captive killed
    // (the camp's one whom Orin took: Halsin here). So the altar is unlocked, and the captive spoken to, before anybody leaves.
    Objective { stays: true, undo: &[ORIN_KILLED_THE_CAPTIVE], ..plain("take the altar's key from Orin", "CTY_Main_A", Goal::Take(ALTAR_KEY), Done::Either(&Done::Held(ALTAR_KEY), &CAPTIVE_FREE)) },
    Objective { stays: true, undo: &[ORIN_KILLED_THE_CAPTIVE], ..plain("unlock the altar Orin's captive lies on", "CTY_Main_A", Goal::Use(ALTAR), CAPTIVE_FREE) },
    Objective {
        optional: true,
        stays: true,
        prefer: &["camp", "safe", "glad"],
        avoid: &["attack", "leave me", "go away"],
        // (Another captive than Halsin goes to the camp by the next night's rest.)
        ..plain("send Halsin home from Orin's altar", "CTY_Main_A", Goal::Talk(HALSIN), Done::Either(&Done::Flag(CAPTIVE_THANKS), &Done::Far(HALSIN, 150.0)))
    },
];

/// What is left of the act once the company's own errands in the city are run, and the end: the Iron Throne, the Foundry, Gortash (in this
/// order: with Gortash dead the brain shuts the Foundry on those who work in it, and the Foundry's end drowns the Throne), the brain.
pub const THRONE: &[Objective] = &[
    // (What the gold is for: the hardest fights of the game are all that is left.)
    plain("stock up in the Lower City's shops", "CTY_Main_A", Goal::Shop(shops::LOWER_CITY), Done::GivenUp("stock up in the Lower City's shops")),
    // Act3b_LOW_BellyOfTheBeast.txt, Act3i_IRN_IronThrone.txt: the Iron Throne is gone
    // to by the submersible under Flymm Cargo (before the Foundry, a switch of which takes it away unvisited). Docked, the party
    // stands in it; the countdown to its ruin starts only down the ladder, and the wheel takes the party straight back.
    plain("look into the cellars by Gortash's people", "CTY_Main_A", Goal::Explore, Done::GivenUp("look into the cellars by Gortash's people")),
    Objective { optional: true, ..plain("hear the fisher about the Waveservants", "CTY_Main_A", Goal::Talk(FISHER), Done::Either(&Done::Step(WAVESERVANTS, "TalkedToFisherman"), &KNOWS_REDHAMMER)) },
    Objective {
        optional: true,
        ..plain("go into the dock warehouse again", "CTY_Main_A", Goal::Reach(DOCK_HATCH, 2.5), Done::Either(&Done::Step(WAVESERVANTS, "EnteredWarehouse"), &KNOWS_REDHAMMER))
    },
    Objective {
        optional: true,
        prefer: &["gold", "pay", "take us", "iron throne", "submersible"],
        avoid: &["murder", "killed", "gortash's lackey", "attack", "serve gortash"],
        ..plain("have Redhammer ready the submersible", "CTY_Main_A", Goal::Talk(REDHAMMER), Done::Either(&Done::Either(&Done::Flag(SUB_READY), &Done::Dead(REDHAMMER)), &THRONE_GONE))
    },
    Objective {
        optional: true,
        once: true,
        rested: true,
        with: &[WYLL],
        prefer: &["dock", "we should hurry", "continue", "press on", "go on"],
        avoid: &["turn back", "turn the submersible", "return", "retreat", "leave", "your father, not mine"],
        ..plain("take the submersible to the Iron Throne", "CTY_Main_A", Goal::Use(SUBMERSIBLE), Done::Either(&Done::LeftLevel("CTY_Main_A"), &THRONE_GONE))
    },
    // (From the first step off the dock the Throne stands eight rounds: who lets whom out, and when they are back aboard, is
    // `combat::arts::throne`'s to say. Once everybody is, the wheel is turned there. Held like the wheel after it, which as the only one
    // held came first: the party docked and left again at once, and the captives drowned, 2026-12-16.)
    Objective {
        held: true,
        with: &[WYLL],
        undo: &[DUKE_KILLED, DUKE_SEEN_DEAD],
        prefer: &["hostages", "gondian", "get out", "free", "go"],
        avoid: &["attack", "leave you", "not my problem"],
        ..plain("let the Iron Throne's captives out", "IRN_Main_A", Goal::Reach(THRONE_LEVER, 3.0), Done::LeftLevel("IRN_Main_A"))
    },
    Objective {
        held: true,
        prefer: &["dock", "continue", "press on", "go on"],
        avoid: &["turn back", "return", "leave"],
        ..plain("take the submersible back up", "IRN_Main_A", Goal::Use(SUB_WHEEL), Done::LeftLevel("IRN_Main_A"))
    },
    // (Hurried: there is nothing to do in there and the ladder is the only way out. As a mere passage it was past once a later step had been
    // given up, and with an older save loaded the party stood in the submersible for good, 2026-12-22.)
    Objective {
        optional: true,
        passage: true,
        hurried: true,
        prefer: &["your son is a hero", "go to our camp", "help the foundry workers", "i saved these hostages"],
        avoid: &["he's all yours", "attack"],
        ..plain("climb out of the submersible", "CTY_Main_A", Goal::Use(SUB_LADDER), Done::Far(SUB_LADDER, 60.0))
    },
];

/// Gortash, once the Throne and the Foundry are gone.
pub const GORTASH_FALL: &[Objective] = &[
    // Act3_WYR_KillDirectorGortash.txt: no pact. Every answer he takes leads to the fight once the Throne or the Foundry is gone, and what
    // he did to Karlach is settled where she stands by: his body, looted with her there, has her say it (GLO_Origin_Karlach_PostEA.txt).
    // (Its ground, for a party that had the last level before it had walked it: what no errand of the city's led over, see `questing::LAST_LOOKS`.)
    Objective {
        with: &[ASTARION],
        ..plain("walk what is left of the Lower City", "CTY_Main_A", Goal::Explore, Done::Either(&Done::GivenUp("walk what is left of the Lower City"), &Done::GivenUp("explore the Lower City")))
    },
    // (Until his stone is the party's, not only until he is dead: with him dead and the stone left on him the party went for the brain without it, 2026-12-23. Nor for ever: given up there, it had the party go back and forth between the two lands. Rested on this side, and Karlach along from here: over there no camp is to be had while he lives, and he was gone at with no slot left, and lost, 2026-12-31. Florrick's cell, where Wyll is wanted, is seen to before.)
    Objective {
        with: &[KARLACH],
        rested: true,
        ..plain(
            "go back to Wyrm's Rock for Gortash",
            "CTY_Main_A",
            Goal::Use(TO_WYRMS_ROCK),
            Done::Either(&Done::LeftLevel("CTY_Main_A"), &Done::Either(&Done::Flag(GORTASH_STONE), &Done::GivenUp("take Gortash's stone, Karlach by him"))),
        )
    },
    // (Rested before the door is opened: he speaks as it is, and the camp lies behind the party by then.)
    Objective { with: &[KARLACH], rested: true, ..plain("go up to Gortash's office", "BGO_Main_A", Goal::Use(OFFICE_DOOR), Done::Either(&Done::Opened(OFFICE_DOOR), &GORTASH_DEAD)) },
    Objective {
        with: &[KARLACH],
        rested: true,
        prefer: &["heard enough", "say goodbye", "heard all we need", "attack"],
        avoid: &["too hasty", "get out of here", "stop this", "easy, karlach", "take the netherstones", "together", "split between us", "morphic pool", "stay with me", "agreed"],
        // (Himself first: "Fancy Footwork" is his death before any of his traps goes off, his grenades and the walls' fire, and every round gives them time.)
        focus: &[GORTASH, "S_WYR_KillDirectorGortash_GortashsBodyguard", "S_WYR_PUZ_Gortash_Office_Capacitor_01"],
        // (Nor is a save loaded where he falls without Karlach: she stood waiting in the sewers a land away, and to fetch her was twice over the bridge more, 2026-12-30.)
        ..plain("kill Gortash in his office", "BGO_Main_A", Goal::Attack(GORTASH), GORTASH_DEAD)
    },
    Objective {
        with: &[KARLACH],
        prefer: &["you've won", "until the very end", "do it together", "fix your engine", "return to avernus"],
        avoid: &["life isn't fair", "bit uglier", "it is what it is"],
        ..plain("take Gortash's stone, Karlach by him", "BGO_Main_A", Goal::Take(GORTASH_GLOVES), Done::Flag(GORTASH_STONE))
    },
];

/// The waypoint of the Lower City nearest the Devil's Fee.
pub(in crate::play::story) const BY_HELSIK: &str = "Lower City Central Wall";

/// The way to the end: back to the Lower City and the boat to the Morphic Pool (what follows is [`super::ending`]'s).
pub const END: &[Objective] = &[
    // (By the map, to beside Helsik's shop, whose errand comes first there; by the gate where that waypoint is not known.)
    plain("return to the Lower City for the brain", "BGO_Main_A", Goal::Travel(BY_HELSIK), Done::LeftLevel("BGO_Main_A")),
    // Act3b_END_EmperorPreludeCave.txt: the boat from the dock takes the party to the pool, with no way back.
    grow!("grow strong enough for the brain", "CTY_Main_A", 12),
    plain("stock up for the brain", "CTY_Main_A", Goal::Shop(shops::LOWER_CITY), Done::GivenUp("stock up for the brain")),
    Objective {
        needs: Some(&grown!("grow strong enough for the brain", 12)),
        prefer: &["go", "board", "ready", "yes"],
        rested: true,
        ..plain("take the boat to the Morphic Pool", "CTY_Main_A", Goal::Use(BOAT), Done::LeftLevel("CTY_Main_A"))
    },
];
