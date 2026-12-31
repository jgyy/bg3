//! The small quests of the Lower City nobody else's line has: the cook's rats, Balduran's sword and Mystic Carrion (his letter, his door,
//! his grave, the drawings of his jars in the Ancient Lair below the house, Thrumbo's heart, the Torch of Revocation). The clown's pieces,
//! the windmill, Ffion and the toys are in `city/rivington.rs`; the head banker's gold is left unpaid (ten thousand pieces
//! the camp does not spare).

use super::super::{plain, Done, Goal, Objective};

/// One who buys fish on the beach under the Heapside Strand, in the middle of where the sahuagin come ashore.
const FISH_CUSTOMER: &str = "S_LOW_BeachSahuagin_Civilian_FishCustomer_d861fb4a-f98c-416a-88a5-a07525b62554";
/// The strongest of them.
const SAHUAGIN_CHAMPION: &str = "S_LOW_BeachSahuagin_Sahuagin_Champion_01_36902e83-9823-418a-8481-8835e95d481c";

/// The Elfsong's cook, whose cellar had the rats (he is called Reevor by his talk: LOW_Elfsong_Reevor).
const ROVEER: &str = "S_LOW_Elfsong_Roveer_3e5b30c3-ae3a-48b6-9394-11adde54ad57";
/// Set when he paid for the rats.
const RATS_PAID: &str = "LOW_Elfsong_State_CellarRats_ReceivedReward_821a1d4c-1042-88af-e2b9-3490f55e8889";
/// The sword the Emperor wore as Balduran, in the hideout behind the Elfsong's wine cask (Act3b_LOW_ElfsongTavern.txt): taking it ends the
/// quest of the hideout.
const BALDURAN_SWORD: &str = "S_LOW_Elfsong_EmperorSword_5e46d5b5-0a24-4e01-adc9-96914091cdbe";
/// The button in the hideout's hall that opens the wall before the sword's room: hidden until somebody of the party notices it, and pressed then as any find is.
const HIDEOUT_BUTTON: &str = "S_LOW_Elfsong_EmperorLair_HiddenButton_2b72ba1d-161b-46e6-8b2a-d202ec7a8346";
/// The skull the Voiceless Penitent keeps in the sewers (Act3b_LOW_SewerBoosters.txt), held by the party it sets `SKULL_HELD`.
const FORSAKEN_SKULL: &str = "S_LOW_ForsakenSkull_f956820a-2f54-4b5f-8894-a403f78921f5";
/// Set when the party holds it.
const SKULL_HELD: &str = "LOW_Sewers_State_HasForsakenSkull_c4f07e23-e2d9-4082-93dd-1c08db73aad2";
/// The skeleton in the coffin by Aelis, who lacks it: the story listens for the skull combined with it.
const FORSAKEN_SKELETON: &str = "S_LOW_ForsakenSkeleton_7d0bd540-c724-44d4-bbb6-32678d30f93f";
/// The journal's booster step that pays for the skull set on its skeleton (320 experience at the eleventh level).
const SKULL_SET: Done = Done::Step("HIDDEN_CTY_Boosters", "LOW_ForsakenSkull");
/// The skull is out of every pack: the skeleton's script does not take it out of the world, and the sewers' headless ghost follows whoever carries it (the user,
/// 2026-12-21: "headless ghost kept following me, just code out that quest and finish it"). The objective is done with the skull gone, not with the step alone.
const SKULL_GONE: Done = Done::Lacks(FORSAKEN_SKULL);
/// Mystic Carrion's letter by Bruc and Pishe's, which has the password in it.
const CARRION_LETTER: &str = "S_LOW_PhilgravesMansion_LetterFatherCarrion_003_6e985e7d-017c-45af-b197-255a6763d940";
/// Set when one of his letters was read.
const CARRION_WORD: &str = "LOW_OskarsBeloved_State_ReadLetter_ee3f0fae-416f-4511-a2e6-30e79685f730";
/// The wall of his house that is a door.
const CARRION_DOOR: &str = "S_LOW_StreetDoor_8f8f545c-5718-47a1-9c3a-f23d10b4e5ab";
/// Set when the word opened it.
const CARRION_OPEN: &str = "LOW_PhilgravesMansion_Event_OpenMagicDoor_020ec7ce-3094-4f4d-bebe-51d298a10128";
/// Mystic Carrion, a mummy lord.
const CARRION: &str = "S_LOW_FatherCarrion_b003409c-364f-4065-94bf-7436001d890e";
/// Set when he was beaten, if only until dawn.
const CARRION_BEATEN: &str = "LOW_FatherCarrion_State_HasBeenKilled_34a30ab8-c0e4-44a1-b2b4-31a5cc65bcea";
/// Set when he is dead for good.
const CARRION_DEAD: &str = "LOW_FatherCarrion_State_IsFullyDead_683c08ad-358d-400f-8dc8-c1a93f31dcac";
/// The drawings in his workshop that tell where his jars are.
const CARRION_DRAWINGS: &str = "S_LOW_CarrionJarDiagrams_c8a2228a-adff-4fcd-b60a-81f81c033e2f";
/// Set when they were read.
const CARRION_DRAWN: &str = "LOW_PhilgravesMansion_State_JarsInBodiesDiscovered_3b3d84a4-7b4f-4c9b-a669-95ba915a603d";
/// Thrumbo, hidden in a wardrobe of the house on the strand.
const THRUMBO: &str = "S_LOW_Thrumbo_c20c1d4e-eea9-473b-b26e-abe5973ba0eb";
/// Set once the heart's jar was thrown up and lies before him (it is in him before: unset is no sign that it came up).
const SEEN_HEART: &str = "LOW_PhilgravesMansion_State_SeenHeart_1afe634c-dc0e-432b-b19c-231cfcffe4fe";
/// The wardrobe Thrumbo hides in, and what the story notes once it was opened (he is on the stage from then on).
const THRUMBOS_WARDROBE: (&str, &str) = ("S_LOW_ThrumboWardrobe_360023df-ad20-483d-a6ad-5543db21d902", "LOW_PhilgravesMansion_Quest_FoundThrumbo_14d2ebc7-b98f-456a-b7f0-cb73ec788826");
/// The jar with Carrion's heart.
const CARRION_HEART: &str = "S_LOW_UNI_CarrionJar_Heart_13d8bafe-6614-4ae8-be27-2e1e1d294492";
/// Set when it is broken.
const HEART_BROKEN: &str = "LOW_PhilgravesMansion_State_HeartIsDestroyed_fcf8164a-742d-4ef4-af61-3773d8891a44";
/// The Torch of Revocation, in the gilded chest of the house on the strand (locked: live, 2026-12-21).
pub(in crate::play::story::walkthrough) const REVOCATION: &str = "S_UNI_LOW_TorchOfRevocation_a042774f-ae71-4d19-9554-ba90cf34d046";
/// The gilded chest that holds it, at the mansion.
const CLIENT_CHEST: &str = "S_LOW_PhilgravesMansion_ClientChest_ee7e8c08-5359-4cc2-932a-42edd01c4de6";
/// In the Lower City, the cook's and the Emperor's: nothing here costs the camp anything.
pub(in crate::play::story::walkthrough) const CITY: &[Objective] = &[
    // (Act3b_LOW_SahuaginAttack.txt: seven of the tenth level come ashore as the first of the party sets foot on the beach under the Strand. Come upon by chance in the runs before, on the way to a
    // waypoint, though it is the best paid fight of the city's streets, some 1,400 points, 2026-12-27.)
    Objective { optional: true, rested: true, ..plain("face the sahuagin on the Strand's beach", "CTY_Main_A", Goal::Reach(FISH_CUSTOMER, 4.0), Done::Dead(SAHUAGIN_CHAMPION)) },
    // LOW_Elfsong_Reevor: the rats are dead already (RatsKilledGlobal); he was never spoken to. (Live: alive, in his kitchen.)
    Objective {
        optional: true,
        prefer: &["good news, chef", "i already killed the rats", "it would be my pleasure"],
        avoid: &["keep your paltry reward", "i don't eat rats", "never kill an innocent"],
        ..plain("tell the Elfsong's cook that his rats are dead", "CTY_Main_A", Goal::Talk(ROVEER), Done::Either(&Done::Flag(RATS_PAID), &Done::Dead(ROVEER)))
    },
    // (In the sewers, by the Voiceless Penitent: no fight, no gold. Aelis's calm is not needed.)
    Objective { optional: true, ..plain("take the forsaken skull from the sewers", "CTY_Main_A", Goal::Take(FORSAKEN_SKULL), Done::Either(&Done::Flag(SKULL_HELD), &SKULL_SET)) },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SKULL_HELD)),
        ..plain("set the forsaken skull on its skeleton", "CTY_Main_A", Goal::Socket(FORSAKEN_SKELETON, &[FORSAKEN_SKULL], 1), Done::Both(&SKULL_SET, &SKULL_GONE))
    },
    // (Its room is walled off till that button is pressed. Astarion was led at the wall, gave the sword up as a detour of 540 m, noticed the button on his way out and pressed it, and went,
    // 2026-12-31; Shadowheart walked four minutes about the city's walls for it the run before.)
    Objective {
        optional: true,
        ..plain("look about the hall of the Emperor's hideout", "CTY_Main_A", Goal::Reach(HIDEOUT_BUTTON, 4.0), Done::Either(&Done::Held(BALDURAN_SWORD), &Done::Near(HIDEOUT_BUTTON, 5.0)))
    },
    // (Live: it still lies there, the githyanki are dead. A good finesse weapon, too.)
    Objective { optional: true, ..plain("take Balduran's old sword from the Emperor's hideout", "CTY_Main_A", Goal::Take(BALDURAN_SWORD), Done::Held(BALDURAN_SWORD)) },
];

/// Mystic Carrion's end, his servant spared.
pub(in crate::play::story::walkthrough) const CARRION_LINE: &[Objective] = &[
    Objective { optional: true, ..plain("read Mystic Carrion's letter", "CTY_Main_A", Goal::UseOnce(CARRION_LETTER), Done::Flag(CARRION_WORD)) },
    Objective {
        optional: true,
        prefer: &["secreta mortuorum"],
        avoid: &["hello? anybody there", "long live gortash", "praise the absolute", "butter knife"],
        ..plain(
            "give Mystic Carrion's door its word",
            "CTY_Main_A",
            Goal::Use(CARRION_DOOR),
            Done::Either(&Done::Flag(CARRION_OPEN), &Done::Either(&Done::Opened(CARRION_DOOR), &Done::Flag(CARRION_BEATEN))),
        )
    },
    // (Level 12, 143 hit points; necrotic and poison do nothing to them, fire hurts the mummies. Best fought in the doorway.)
    Objective {
        optional: true,
        rested: true,
        prefer: &["cleanse your stain", "your carcass i'm interested in", "put you back in the grave"],
        avoid: &["you've got a deal", "hand over", "i'll bring you thrumbo", "necromancy of thay"],
        focus: &[CARRION],
        ..plain("put Mystic Carrion in his grave", "CTY_Main_A", Goal::Attack(CARRION), Done::Flag(CARRION_BEATEN))
    },
    // (Below the house, past the alarm door on the first floor, S_LOW_PhilgravesBasementGuardedDoor_717a919a-e1e0-4ca3-b2da-eac784afae00: its alarm
    // only wakes a household that is dead by then.) `sleepless`: no long rest from here to the broken jar.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(CARRION_BEATEN)),
        ..plain("read what Mystic Carrion drew of his jars", "CTY_Main_A", Goal::UseOnce(CARRION_DRAWINGS), Done::Either(&Done::Flag(CARRION_DRAWN), &Done::Flag(HEART_BROKEN)))
    },
    // (He was given up on as not on the stage, his wardrobe four metres off never opened, and the jar was left whole, 2026-12-31.)
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(CARRION_DRAWN)),
        ..plain(
            "open the wardrobe that Thrumbo hides in",
            "CTY_Main_A",
            Goal::Use(THRUMBOS_WARDROBE.0),
            Done::Either(&Done::Flag(THRUMBOS_WARDROBE.1), &Done::Either(&Done::Flag(HEART_BROKEN), &Done::Dead(THRUMBO))),
        )
    },
    // LOW_PhilgravesMansion_Thrumbo: once the drawings were read he brings it up by himself.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Flag(CARRION_DRAWN)),
        prefer: &[
            "i know where carrion keeps his canopic jar",
            "i already found his lair",
            "i killed mystic carrion",
            "i'll help you. what can i do",
            "i killed carrion myself",
            "don't worry - i killed mystic carrion",
        ],
        avoid: &[
            "attack",
            "i'd rather just kill you",
            "will you die quietly",
            "offered a generous price",
            "you're the price he demanded",
            "bring you home",
            "not getting involved",
            "jar grants immortality",
        ],
        ..plain("have Thrumbo bring up Carrion's heart", "CTY_Main_A", Goal::Talk(THRUMBO), Done::Either(&Done::Flag(SEEN_HEART), &Done::Either(&Done::Flag(HEART_BROKEN), &Done::Dead(THRUMBO))))
    },
    Objective {
        optional: true,
        sleepless: true,
        // (Not while the jar is in him: the casts at it did nothing, live, 2026-12-21, "left it as it was".)
        needs: Some(&Done::Either(&Done::Flag(SEEN_HEART), &Done::Dead(THRUMBO))),
        ..plain("break the jar with Carrion's heart", "CTY_Main_A", Goal::Attack(CARRION_HEART), Done::Either(&Done::Flag(HEART_BROKEN), &Done::Flag(CARRION_DEAD)))
    },
    // (A long rest between his end and the jar's raises him in his hall, 2026-12-27.)
    Objective {
        optional: true,
        needs: Some(&Done::Flag(HEART_BROKEN)),
        prefer: &["put you back in the grave"],
        avoid: &["you've got a deal", "hand over", "necromancy of thay"],
        focus: &[CARRION],
        ..plain("lay Mystic Carrion to rest for good", "CTY_Main_A", Goal::Attack(CARRION), Done::Either(&Done::Flag(CARRION_DEAD), &Done::Dead(CARRION)))
    },
    // (Its lock is picked as any container's is: the order to take the torch out of a locked chest did nothing.)
    Objective { optional: true, ..plain("open Carrion's gilded chest", "CTY_Main_A", Goal::Use(CLIENT_CHEST), Done::Either(&Done::Held(REVOCATION), &Done::Opened(CLIENT_CHEST))) },
    Objective { optional: true, ..plain("take the Torch of Revocation from Carrion's chest", "CTY_Main_A", Goal::Take(REVOCATION), Done::Held(REVOCATION)) },
];
