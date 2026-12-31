//! The first act's side quests of the Underdark that are done among the myconids: past their sentinel, Sovereign Spaw's errand
//! against the duergar (and the antidote off the lone duergar's body for the poisoned gnome on Spaw's platform), the head of Nere
//! brought back to Spaw, Omeluum's draught against the tadpole, Derryth Bonecloak told of her husband, and the Arcane Tower's automaton
//! answered with the line of the play read below him (Act1_UND_MyconidCircle*.txt, Act1_UND_LoneDuergar.txt, Act1_UND_MyconidRevenge.txt,
//! Act1_UND_SocietyOfBrilliance.txt, Act1_UND_MushroomHunter.txt, Act1_UND_ArcaneTower.txt). All of it is optional: each step stands aside when what it needs
//! does not hold, and is given up when nothing comes of it.
//!
//! [`LATE`] has what is left of the Underdark once the surface's side quests are done: Glut's quest ended the way that spares Spaw's
//! colony, the sovereign's refuge reached for Spaw's reward, and the Dark Justiciar's diary read (bg3.wiki "Avenge Glut's Circle",
//! "Defeat the Duergar Intruders", "Help the Spirit of the Amulet").
//!
//! Left out on purpose, each for the harm it does (research of 2026-12-18, the dialogs read from the game's own files):
//! the amulet of the spirit itself, in an adamantine chest on the lava lake's island that wakes its magma elementals (walks over
//! lava kill out of battle; the quest ends only in the third act); the mushroom picker Baelen, in a field of exploding bibberbang that the party cannot be walked
//! through; the Kuo-toa god, whose temple lies in a land above the party's level at this stretch and whose talk is a fight where a
//! roll fails.

use super::super::*;
use crate::play::story::chart::LIFT_RING;

/// The sentinel at the myconids' first checkpoint, whose talk lets the party into the colony (Act1_UND_MyconidCircle_Checkpoints.txt:4).
const SENTINEL: &str = "S_UND_CheckpointMyconid_000_8b3007b5-33e5-4b62-b390-66d2307267a4";
/// Sovereign Spaw, who rules the myconid circle (Act1_UND_MyconidCircle.txt:12).
const SPAW: &str = "S_UND_MyconidSovereign_ea0f222f-eaad-4d83-bbcd-cbae51ccf265";
/// Gekh Coal, the lone duergar of the Decrepit Village (Act1_UND_LoneDuergar.txt:8), who carries the antidote for the gnome's poison
/// (Act1_UND_MyconidCircle_InjuredGnome.txt:41).
const GEKH: &str = "S_UND_LoneDuergar_05c338d9-4590-4c4b-b87e-8c27ea2c2b18";
/// The antidote he carries (Act1_UND_MyconidCircle_InjuredGnome.txt:24).
const ANTIDOTE: &str = "S_UND_InjuredGnome_DuergarAntidote_a176e33f-37f4-4035-a172-310749dcebfa";
/// Thulla, the poisoned gnome on Spaw's platform (Act1_UND_LoneDuergar.txt:434).
const THULLA: &str = "S_GLO_InjuredGnome_fcf53ac7-1805-4e57-b6ed-4f7b0f90cf96";
/// Derryth Bonecloak, the dwarf who trades in the colony and sent her husband out for mushrooms (Act1_UND_MushroomHunter.txt:46).
pub(in crate::play::story::walkthrough) const DERRYTH: &str = "S_GLO_Derryth_2b537d2a-14c8-43b3-ab71-d537c925a2a7";
/// Baelen Bonecloak, her husband, caught in the field of bibberbang (Act1_UND_MushroomHunter.txt:13).
pub(in crate::play::story::walkthrough) const BAELEN: &str = "S_GLO_Baelen_711bd763-780d-4132-9662-3a8a06da6b1b";
/// Bernard, the Arcane Tower's automaton on its top floor, about (-27, 52, -284) (Act1_UND_ArcaneTower.txt:6).
const BERNARD: &str = "S_UND_Automaton_5038c0f2-0022-4699-82ce-a319b30616bb";
/// The play on the floor below him, about (-26, 43, -296), whose opening stanza is his riddle (Act1_UND_ArcaneTower.txt:72).
const PEACE_PLAY: &str = "S_UND_ClericPoem_Peace_c294ca4c-b2e1-4ebd-81ff-5a6fd6fa12e5";
/// Set once the play is read and closed (`DB_BookFlags`, _Greevers_Little_Helpers.txt:3986-3996): his riddle's answer is known.
const PEACE_KNOWN: &str = "UND_ArcaneTower_Knows_PoemPeace_c50a156f-5a2f-4c00-bd4e-b8fdf5cf87a2";
/// Set on him once he serves the party (answered right; Act1_UND_ArcaneTower.txt:62-66).
const BERNARD_SERVES: &str = "UND_Automaton_State_Serving_7a876651-c549-9b90-6a8a-37b25380beea";
/// Nere's head, the item taken off his body (Act1_UND_MyconidRevenge.txt:5).
const NERE_HEAD: &str = "S_UND_MyconidRevenge_NereHead_ac566f0d-9a24-4b91-a703-af913494ef0b";
/// Blurg the hobgoblin, the Society of Brilliance's scholar, who sends for Omeluum (the shops' name for him; the story's goals name him
/// `S_UND_SocietyOfBrilliance_Hobgoblin`, the same GUID: Act1_UND_SocietyOfBrilliance.txt:5-13, GLO_SocietyOfBrilliance.txt:5).
const BLURG: &str = "S_GLO_SocietyOfBrilliance_Hobgoblin_db424bf6-81ad-463d-8974-f73f1df5af09";
/// Omeluum, the mind flayer of the Society (GLO_SocietyOfBrilliance.txt:4).
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// The Tongue of Madness he asks for, one of the Arcane Tower's mushrooms (objects/WLD_Main_A.txt:5360). He asks for the kind, not the
/// mushroom (Act1_UND_SocietyOfBrilliance.txt:51-55, its template): this one stands with two more about (165, 6, -432), in the tower's
/// secret basement; two others on its first floor, about (-29, 22, -293), the tower's generator below them at (-34, 3, -284).
const TONGUE_OF_MADNESS: &str = "S_UND_ArcaneTower_TongueOfMadness_000_820e3e06-58f0-4563-9040-3c463308d2e5";
/// One of the Tongues of Madness on the tower's first floor, under the entrance hall.
const TOWER_TONGUE: &str = "S_UND_ArcaneTower_TongueOfMadness_001_61f3bb4e-f087-4af1-91c3-7c7f6d1e3c0b";
/// The Timmask spore he asks for, another of them (objects/WLD_Main_A.txt:5139), about (161, 4, -415); three more on the tower's first
/// floor, about (-43, 23, -271).
const TIMMASK_SPORE: &str = "S_UND_ArcaneTower_TimmaskSpore_000_7cce6b6c-704a-410c-8246-e7b49d5de550";
/// One of the Timmask spores on the tower's first floor.
const TOWER_TIMMASK: &str = "S_UND_ArcaneTower_TimmaskSpore_001_36ab6ea3-6953-433e-ba45-8158fe838388";
/// The tower's generator, on its ground floor (-38, 1, -284), behind the garden door (-53, 2, -293), a lock picked (Act1_UND_ArcaneTower.txt:16, 335-343).
const GENERATOR: &str = "S_UND_ArcaneTower_Generator_dc8f6966-c4e1-4625-96dc-39caf1960ffd";
/// Set once the generator is fed a Sussur bloom: the turrets, in the garden and in the hall, go quiet and the lifts run (25 experience).
const TOWER_POWER: &str = "UND_ArcaneTower_MainPowerOn_9423ae80-9b08-4fda-95c6-1832f753ca2b";
/// The tower has power.
const TOWER_ON: Done = Done::Flag(TOWER_POWER);
/// The Sussur blooms the generator is fed: two of the tree in Dread Hollow, on the upper level beside the way to the tower, about (-37, 36, -160) and
/// (-16, 35, -119), and the two in the garden below the tower, about (-77, 1, -280) and (-82, 2, -282). A bloom carried shuts the turrets down about it
/// (bg3.wiki, Arcane Turret: held by a nearby character, or placed), which the way to the garden needs: it runs by the railing's breach, 8 m from a turret.
pub(crate) const BLOOMS: [&str; 4] = [
    "S_UND_SussurFlower_000_bed936c2-370c-461b-aa97-d8f1e8a6492f",
    "S_UND_SussurFlower_001_bc63faa4-22d4-4103-a37f-302a95ce563c",
    "S_UND_SussurFlower_004_6bc6f49f-8c1c-47ef-8563-d6149068a50f",
    "S_UND_SussurFlower_005_6599d878-8486-4610-9106-aec025395688",
];
/// The steps that take a bloom along, and the one it is for: the blooms are laid down again where that one is not to be done (`pack::blooms`).
/// (Those of the garden, by the generator's own door: one of the tree's was carried 200 m into a bulette's fight, and laid down for want of a way to the tower, 2026-12-25.)
pub(crate) const TAKEN_BY: [&str; 2] = ["take a Sussur bloom from the Arcane Tower's garden", "take the other Sussur bloom from the Arcane Tower's garden"];
/// See [`TAKEN_BY`].
pub(crate) const FOR_THE_TOWER: &str = "wake the Arcane Tower's generator with a Sussur bloom";
/// A bloom is in a pack.
const BLOOM_HELD: Done = Done::Either(&Done::Either(&Done::Held(BLOOMS[0]), &Done::Held(BLOOMS[1])), &Done::Either(&Done::Held(BLOOMS[2]), &Done::Held(BLOOMS[3])));
/// The tower's turrets, eleven hit points each, in the order the way in passes them: two outside, the second by the entrance terrace, and two in the entrance hall. They fire at
/// whoever they see till the generator has power, and are shot down before anything is done under them.
const TURRETS: [&str; 4] = [
    "S_UND_ArcaneTurret_000_74d25e29-aaf7-4f6a-8ea3-9440a13b1aca",
    "S_UND_ArcaneTurret_001_36cdd687-e6b1-4b98-8669-10a008d56892",
    "S_UND_ArcaneTurret_003_869b712b-9865-484f-9491-725ddfed23e5",
    "S_UND_ArcaneTurret_002_8f68ae5f-9b61-490d-affe-51da080ab41b",
];
/// What a turret shot down bears: the story raises it again at once and switches it off for good (Act1_UND_ArcaneTower.txt:294-310). (Waited for to be dead, the two in the hall were
/// shot down over and over, from the one to the other and back, for minutes, 2026-12-25.)
const TURRET_OFF: &str = "UND_ARCANE_TURRET_DEACTIVATED";
/// The step `name` that shoots down the turret `which` of [`TURRETS`], for a party that comes for Omeluum's mushrooms.
const fn turret(name: &'static str, which: &'static str, down: &'static Done) -> Objective {
    Objective { optional: true, braves: true, rested: true, needs: Some(&Done::Flag(OMELUUM_SEARCHED)), ..plain(name, "WLD_Main_A", Goal::Attack(which), Done::Either(down, &TOWER_ON)) }
}
/// What the tower's mushrooms, its play and its automaton need: Omeluum's asking, and the tower's power (the lifts to the upper floors are dead, and the
/// hall's turrets live, without it: the party was shot down to 7 hit points at the entrance, 2026-12-19).
const TOWER_AND_OMELUUM: Done = Done::Both(&Done::Flag(OMELUUM_SEARCHED), &TOWER_ON);
/// The two mushrooms he asks for by their kind (`DB_UND_SocietyOfBrilliance_MushroomsToFind`): any of the tower's five tongues and four spores will do. (The party picked up the second of the
/// tongues, by the way to the first, and with only two of them known by name went off without ever bringing it to him, 2026-12-30.)
const ANY_TONGUE: &str = "~CONS_Mushrooms_TongueOfMadness_714a8375-9eb4-438d-a191-f5b4b1e86cc3";
/// See [`ANY_TONGUE`].
const ANY_TIMMASK: &str = "~CONS_Mushrooms_SporeTimmask_8e2dd06c-c62f-4235-b0f8-f353c6b1ec9d";
/// A Tongue of Madness is in a pack (any of them: the journal's GLO_Tadpole "FoundTongue", Act1_UND_SocietyOfBrilliance.txt:533-552),
/// or the mushrooms are given.
const TONGUE_HAD: Done = Done::Either(&Done::Held(ANY_TONGUE), &Done::Either(&Done::Step("GLO_Tadpole", "FoundTongue"), &Done::Flag(MUSHROOMS_GIVEN)));
/// A Timmask spore is in a pack (the journal's "FoundSpore"), or the mushrooms are given.
const TIMMASK_HAD: Done = Done::Either(&Done::Held(ANY_TIMMASK), &Done::Either(&Done::Step("GLO_Tadpole", "FoundSpore"), &Done::Flag(MUSHROOMS_GIVEN)));
/// His Ring of Mind-Shielding (Act1_UND_SocietyOfBrilliance.txt:47).
const RING_OF_MIND_SHIELDING: &str = "S_UND_SocietyOfBrilliance_RingOfMindShielding_000_1274d7b0-63e3-47b8-820d-4ead0e0976c7";

/// Set once the sentinel has let the party into the colony (Act1_UND_MyconidCircle_Checkpoints.txt:10).
const GAINED_ACCESS: &str = "UND_MyconidCircle_State_GainedAccess_fb9b0ee2-a499-cef2-fd3e-d9556050ea6a";
/// Set when the myconids turn on the party (a roll lost at the checkpoint, a blow, a wrong word to Spaw): Act1_UND_MyconidCircle.txt:743.
const MYCONIDS_HOSTILE: &str = "UND_MyconidCircle_State_Hostile_d0fe87bc-0b67-e446-1543-ac3b5e07e16d";
/// Set once Spaw's errand against the duergar is taken (Act1_UND_MyconidCircle.txt:147: the journal's "Agreed").
const ERRAND_TAKEN: &str = "UND_MyconidCircle_AcceptedQuest_3aa48080-074b-457d-acbc-fcb970d9912b";
/// Set once the lone duergar is beaten (Act1_UND_LoneDuergar.txt:416).
const DUERGAR_SLAIN: &str = "UND_MyconidCircle_Quest_LoneDuergar_PermaDefeated_414e8493-33b0-25e8-c83b-a34b8f128394";
/// Set once Spaw has told its reward (Act1_UND_MyconidCircle.txt:149, 502).
const SPAW_REWARD_TOLD: &str = "UND_MyconidCircle_MyconidSovereignReward_bba639f4-7dde-fccb-2572-f88fdaf67af5";
/// Set once the poisoned gnome is cured (Act1_UND_MyconidCircle_InjuredGnome.txt:61).
const GNOME_CURED: &str = "UND_MyconidCircle_InjuredGnome_Healed_6dd9c64e-a6b0-47d5-87f6-b1a1c49d3ab4";
/// Set once Blurg has sent for Omeluum (Act1_UND_SocietyOfBrilliance.txt:160).
const OMELUUM_SENT_FOR: &str = "UND_SocietyOfBrilliance_State_MindFlayerWasSummoned_890cb41b-8831-4e4d-8fa7-f60958db6bc1";
/// Set while Omeluum stands by Blurg (Act1_UND_SocietyOfBrilliance.txt:389).
const OMELUUM_HERE: &str = "UND_SocietyOfBrilliance_State_MindFlayerPresent_75f84546-ec41-4e44-b274-dbb1e14be7fb";
/// Set once his mind has searched the party's tadpole (Act1_UND_SocietyOfBrilliance.txt:521; set by his talk, see its dialog).
const OMELUUM_SEARCHED: &str = "UND_SocietyOfBrilliance_MindFlayer_State_ConnectionPerformed_804aadb8-783b-4d78-9b41-85030a0ba11e";
/// Set once Omeluum holds the mushrooms he asked for (Act1_UND_SocietyOfBrilliance.txt:279).
const MUSHROOMS_GIVEN: &str = "UND_SocietyOfBrilliance_State_GaveMushrooms_1457288d-4dfb-779f-5d4c-afdffcb79fc3";
/// Set when Omeluum turns on the party (Act1_UND_SocietyOfBrilliance.txt:411).
const OMELUUM_HOSTILE: &str = "UND_SocietyOfBrilliance_State_Hostile_610268dd-8c8e-7492-db38-b37f08c36685";

/// What the checkpoint's sentinel is answered: the truth about the parasite (no roll; a roll lost to a myconid's song turns the whole
/// colony on the party), and what is not.
const SENTINEL_HEARD: (&[&str], &[&str]) = (
    &["tell the truth of the parasite", "i sense your fear"],
    &["traveller seeking adventure", "purpose is private", "[intimidation]", "roar", "kill you", "need your permission", "counter with your own memory", "kneel", "let me pass", "conjure tranquil"],
);
/// What Spaw is answered, in the two talks that matter (the errand taken; the duergar's fall told, which brings the reward and the
/// charge to bring Nere's head), and what is not (the words that set the colony on the party).
const SPAW_HEARD: (&[&str], &[&str]) = (
    &["sure, i can handle those duergar", "i'll cleanse the rot", "i will cleanse the rot", "the duergar are slain", "consider it done"],
    &[
        "forget it",
        "kill them yourself",
        "attack the sovereign",
        "mushroom soup",
        "named me poorly",
        "bring you death",
        "repulsive",
        "die by my hand",
        "end it",
        "enough of running your errands",
        "will not be intimidated",
        "no duergar is",
        "treachery",
    ],
);
/// What the lone duergar is answered where his talk begins first (the blow he is to be dealt, not the hunt of the runaway gnome for
/// her boots that every kind word leads into), and what is not.
const GEKH_HEARD: (&[&str], &[&str]) =
    (&["attack him"], &["i'll help you", "maybe i could help", "see what can be done", "don't work for free", "true soul", "absolute", "infiltrator", "slave", "boots"]);
/// What the poisoned gnome is given (whatever cures her, the antidote first), and what is not (her boots by force, her life).
const THULLA_HEARD: (&[&str], &[&str]) = (
    &["give her the antidote", "give her an antitoxin", "give her a remedial potion", "give her an elixir of poison resistance", "give her the elixir of silvanus"],
    &["take the boots", "finish her off", "worth taking", "step back", "prolong your pain", "need my slaves"],
);
/// What Blurg is answered (the tadpole told, the mind flayer sent for and heard out), and what is not.
const BLURG_HEARD: (&[&str], &[&str]) = (
    &[
        // (The tadpole comes up only once his Society is asked of: a host who asked for his wares first was never told more, and Omeluum never came, 2026-12-27.)
        "never heard of the society",
        "a mind flayer infected me with a tadpole",
        "explain the whole story",
        "stifle your revulsion",
        "relax and let omeluum",
        "swallow your disgust",
        "the myconids wouldn't appreciate",
        "do you know anything about ceremorphosis",
        "never seen a hobgoblin",
        "tell blurg about the tadpole",
        "can i talk to omeluum again",
    ],
    &["never mind", "nothing to do with you", "attack", "die", "i'd rather not", "i'd never trust", "not refraining", "you'll die", "not your business", "slaves", "a privilege"],
);
/// What Omeluum is answered when the tadpole is first put to him, and what is not.
const OMELUUM_HEARD: (&[&str], &[&str]) = (
    &["learn more about the tadpole", "relax and allow", "lovely. so where do i find these mushrooms", "all right. i'll come back when i find the mushrooms"],
    &["never mind", "done with mind flayers", "abomination", "no trusting a mind flayer", "attack"],
);
/// What Omeluum is answered with the mushrooms in hand: they are given, and the draught he makes of them is drunk (its dazes and
/// poisons pass: the one answer that the dialogs' words to be refused would block is made good in `dialog::answers`), and what is not.
const DRAUGHT_HEARD: (&[&str], &[&str]) = (
    &[
        "i found those mushrooms",
        "i think i already have",
        "here. i made a potion",
        "take a look at those mushrooms",
        "do you still have that potion",
        "drink the potion",
        "resist the panic from within",
        "drown out the tadpole",
        "wall off your mind",
        "draw on your willpower",
        "focus on the present",
    ],
    &["stare into the swirling abyss", "let the terror take you", "never mind", "attack", "abomination"],
);
/// What Omeluum is answered about his ring: what costs nothing (the tale of the nautiloid, a debt owed), never his gold or a threat.
const RING_HEARD: (&[&str], &[&str]) = (
    &[
        "i want that ring to protect my mind",
        "how about i tell you more about that nautiloid",
        "give a dramatic retelling",
        "offer a detailed, logical analysis",
        "enrich your story",
        "i've flown on a mind flayer ship",
        "perform the tale",
        "you owe me",
    ],
    &[
        "i have gold",
        "enough gold",
        "i want this power",
        "keep your ring",
        "not in the mood for sharing",
        "too risky",
        "count me out",
        "abomination",
        "attack",
        "your life",
        "run you through",
        "[intimidation]",
        "never mind",
    ],
);
/// What Spaw is answered when Nere's head is brought.
/// What Derryth is told of Baelen (UND_MyconidCircle_DwarvenAlchemist): his death, plainly (her answers are no fight). ("What are you doing
/// down here?" was asked first and the news only after, 2026-12-18: the line is "I met him in a field of deadly mushrooms. He died there.")
const DERRYTH_HEARD: (&[&str], &[&str]) = (&["he died there", "baelen died in a field", "baelen is dead", "i met baelen", "what are you doing down here"], &["attack"]);
/// What Bernard is answered (UND_ArcaneTower_Automaton): the play's next line, then his questions; never the three wrong answers, each
/// a fight ("Now steel shall ring"), nor the attack.
const BERNARD_HEARD: (&[&str], &[&str]) =
    (&["or art thou friend", "what is this place", "who are you"], &["out of my way", "i'm a friend", "a </i>foe", "a foe", "attack it", "berserk", "hold your hands"]);
/// What else Bernard is told of the poems lying about the tower, once he serves: he gives the ring of its lift for one of them, whatever was meant as a gift for another, and a hug for the
/// third. The fourth has him run mad.
const POEMS_TOLD: (&[&str], &[&str]) = (&["how can i trust", "these empty sheets", "can i hold your hands", "yes, please"], &["a light in every living thing", "out of my way", "attack it"]);
/// The flag of the poem of secrets having been read, which lies on the tower's second floor.
const SECRET_KNOWN: &str = "UND_ArcaneTower_Knows_PoemSecret_a13865ed-6c65-4e3b-bde6-592a832feb75";
/// That poem.
const SECRET_POEM: &str = "S_UND_ClericPoem_Secret_681db24e-8658-4c43-b462-1e6cebdb42a9";
/// The chest of the cleric Lenore on the tower's hidden floor.
const LENORES_CHEST: &str = "S_UND_ClericSecretChest_99ef091e-23b0-4dea-8c5e-956e73500543";
/// What Nere's head is brought to Spaw with.
const NERE_HEAD_HEARD: (&[&str], &[&str]) = (&["brought you nere's head"], &["named me poorly", "bring you death", "repulsive", "die by my hand", "treachery"]);

/// The objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The sentinel at the colony's first checkpoint (Act1_UND_MyconidCircle_Checkpoints.txt:4-18; dialog UND_MyconidCircle_CheckpointGuard_000).
    // Told the truth of the parasite it lets the party in at once; a roll lost to its song ("a traveller seeking adventure", a threat)
    // turns the colony hostile for good, and that is taken back.
    Objective {
        optional: true,
        prefer: SENTINEL_HEARD.0,
        avoid: SENTINEL_HEARD.1,
        undo: &[MYCONIDS_HOSTILE],
        ..plain("tell the myconids' sentinel the truth of the parasite", "WLD_Main_A", Goal::Talk(SENTINEL), Done::Flag(GAINED_ACCESS))
    },
    // Spaw's errand (dialog UND_MyconidSovereign; the journal's UND_MyconidCircle "Agreed", 20 experience at level 4): the duergar by the
    // lake are to be put down. Taken with the words that need no roll; if they were slain before the talk, the same talk tells it and
    // has the reward.
    Objective {
        optional: true,
        prefer: SPAW_HEARD.0,
        avoid: SPAW_HEARD.1,
        undo: &[MYCONIDS_HOSTILE],
        needs: Some(&Done::Flag(GAINED_ACCESS)),
        ..plain("hear Sovereign Spaw out on the duergar by the lake", "WLD_Main_A", Goal::Talk(SPAW), Done::Either(&Done::Flag(ERRAND_TAKEN), &Done::Flag(SPAW_REWARD_TOLD)))
    },
    // The lone duergar at the Decrepit Village (Act1_UND_LoneDuergar.txt; Gekh Coal, with three more of his lying hidden by him): Spaw's
    // errand, taken first, is the cause, and a long rest comes before it where the party is worn. Not talked with: each kind word is the
    // hunt of the gnome for her boots, which is done only over her body.
    Objective {
        optional: true,
        rested: true,
        prefer: GEKH_HEARD.0,
        avoid: GEKH_HEARD.1,
        focus: &[GEKH],
        needs: Some(&Done::Flag(ERRAND_TAKEN)),
        ..plain("put down Gekh Coal, the lone duergar of the Decrepit Village", "WLD_Main_A", Goal::Attack(GEKH), Done::Either(&Done::Dead(GEKH), &Done::Flag(DUERGAR_SLAIN)))
    },
    // The antidote he carries (Act1_UND_MyconidCircle_InjuredGnome.txt:41): taken off his body unless the looting in passing took it.
    Objective {
        optional: true,
        needs: Some(&Done::Dead(GEKH)),
        ..plain("take the antidote off the lone duergar's body", "WLD_Main_A", Goal::Take(ANTIDOTE), Done::Either(&Done::Held(ANTIDOTE), &Done::Flag(GNOME_CURED)))
    },
    // Spaw told of the duergar's fall (the journal's "GotReward", 60 experience at level 4); the same talk charges the party to bring
    // Nere's head ("Consider it done": the head is then taken off his body at Grymforge, and is brought back below).
    Objective {
        optional: true,
        prefer: SPAW_HEARD.0,
        avoid: SPAW_HEARD.1,
        undo: &[MYCONIDS_HOSTILE],
        needs: Some(&Done::Flag(DUERGAR_SLAIN)),
        ..plain("tell Sovereign Spaw the duergar are slain", "WLD_Main_A", Goal::Talk(SPAW), Done::Flag(SPAW_REWARD_TOLD))
    },
    // Thulla, poisoned on Spaw's platform (the journal's UND_DuergarPoison "GnomeCured", 25 experience at level 4): cured with the antidote;
    // never her boots taken by force, never her life.
    Objective {
        optional: true,
        prefer: THULLA_HEARD.0,
        avoid: THULLA_HEARD.1,
        needs: Some(&Done::Held(ANTIDOTE)),
        ..plain("cure the poisoned gnome on Spaw's platform", "WLD_Main_A", Goal::Talk(THULLA), Done::Flag(GNOME_CURED))
    },
    // Omeluum (Act1_UND_SocietyOfBrilliance.txt; dialogs UND_MyconidCircle_SocietyOfBrilliance_Scholar and ..._MindFlayer; the quest steps
    // carry no experience, the reward is the tadpole power Survival Instinct, `UND_SocietyOfBrilliance_Event_UnlockSkill_b2d82eef-...`, line
    // 43 and 337 there). Blurg sends for him once the tadpole is told.
    Objective {
        optional: true,
        prefer: BLURG_HEARD.0,
        avoid: BLURG_HEARD.1,
        undo: &[OMELUUM_HOSTILE, MYCONIDS_HOSTILE],
        ..plain("have Blurg send for Omeluum, the mind flayer of the Society", "WLD_Main_A", Goal::Talk(BLURG), Done::Flag(OMELUUM_SENT_FOR))
    },
    // His mind searches the tadpole, and he tells what he needs for the draught (a Tongue of Madness and a Timmask spore).
    Objective {
        optional: true,
        prefer: OMELUUM_HEARD.0,
        avoid: OMELUUM_HEARD.1,
        undo: &[OMELUUM_HOSTILE],
        needs: Some(&Done::Flag(OMELUUM_HERE)),
        ..plain("let Omeluum search the tadpole", "WLD_Main_A", Goal::Talk(OMELUUM), Done::Flag(OMELUUM_SEARCHED))
    },
    // (The turrets' fire is borne, for what is out for here (`braves`): the way in passes turret 001's guns, which struck the host and Karlach for five
    // points a shot while Wyll carried a bloom, and fled from, the generator was never reached, 2026-12-19. Powered, they are off for good.)
    turret("shoot down the turret on the way to the Arcane Tower", TURRETS[0], &Done::Status(TURRET_OFF, TURRETS[0])),
    turret("shoot down the turret by the Arcane Tower's entrance", TURRETS[1], &Done::Status(TURRET_OFF, TURRETS[1])),
    turret("shoot down the first turret in the Arcane Tower's hall", TURRETS[2], &Done::Status(TURRET_OFF, TURRETS[2])),
    turret("shoot down the second turret in the Arcane Tower's hall", TURRETS[3], &Done::Status(TURRET_OFF, TURRETS[3])),
    // The two mushrooms Omeluum asks for, on the tower's first floor: down from the entrance hall's south balcony by the fungus caps (`chart::ladders::DROPS`), with no power needed.
    Objective {
        optional: true,
        braves: true,
        needs: Some(&Done::Flag(OMELUUM_SEARCHED)),
        ..plain("pick the Tongue of Madness on the Arcane Tower's first floor", "WLD_Main_A", Goal::Take(TOWER_TONGUE), TONGUE_HAD)
    },
    Objective {
        optional: true,
        braves: true,
        needs: Some(&Done::Flag(OMELUUM_SEARCHED)),
        ..plain("pick the Timmask spore on the Arcane Tower's first floor", "WLD_Main_A", Goal::Take(TOWER_TIMMASK), TIMMASK_HAD)
    },
    // The tower's power (the wiki: "feed a Sussur bloom to the generator"; the script reacts to the bloom combined with it): a bloom of the garden, down the rest of the fungus caps,
    // then the generator behind the garden door.
    Objective { optional: true, braves: true, ..plain(TAKEN_BY[0], "WLD_Main_A", Goal::Take(BLOOMS[2]), Done::Either(&BLOOM_HELD, &TOWER_ON)) },
    Objective { optional: true, braves: true, ..plain(TAKEN_BY[1], "WLD_Main_A", Goal::Take(BLOOMS[3]), Done::Either(&BLOOM_HELD, &TOWER_ON)) },
    // (Only with a bloom in a pack: with none, the order stood the host 15 s at the beach before it was given up, 2026-12-19.)
    Objective { optional: true, braves: true, needs: Some(&BLOOM_HELD), ..plain(FOR_THE_TOWER, "WLD_Main_A", Goal::Socket(GENERATOR, &BLOOMS, 1), TOWER_ON) },
    // The same two in the tower's secret basement (objects/WLD_Main_A.txt:5360, 5139; "be cautious: those that have taken root are quite dangerous", he says), where those above were not
    // to be had: its lift alone leads there.
    Objective {
        optional: true,
        braves: true,
        needs: Some(&TOWER_AND_OMELUUM),
        ..plain("pick the Tongue of Madness in the Arcane Tower's basement", "WLD_Main_A", Goal::Take(TONGUE_OF_MADNESS), TONGUE_HAD)
    },
    Objective { optional: true, braves: true, needs: Some(&TOWER_AND_OMELUUM), ..plain("pick the Timmask spore in the Arcane Tower's basement", "WLD_Main_A", Goal::Take(TIMMASK_SPORE), TIMMASK_HAD) },
    // Bernard, the automaton on the tower's top floor (bg3.wiki "Bernard"; UND_ArcaneTower_Automaton): he greets with the opening stanza
    // of a play and wants its next line, and every other answer is a fight. The play lies on the floor below him: read first (opened
    // where it lies and closed: the flag is set as its window closes), then he is answered, and serves (the tower's lift and its secret
    // ring after). `talkers::fair` keeps the talk-to-everybody away from him till the line is known (2026-12-18).
    Objective { optional: true, braves: true, needs: Some(&TOWER_ON), ..plain("read the play on the Arcane Tower's upper floor", "WLD_Main_A", Goal::Use(PEACE_PLAY), Done::Flag(PEACE_KNOWN)) },
    Objective {
        optional: true,
        prefer: BERNARD_HEARD.0,
        avoid: BERNARD_HEARD.1,
        needs: Some(&Done::Flag(PEACE_KNOWN)),
        ..plain("answer the Arcane Tower's automaton with the play's line", "WLD_Main_A", Goal::Talk(BERNARD), Done::Either(&Done::On(BERNARD_SERVES, BERNARD), &Done::Dead(BERNARD)))
    },
    // The tower's hidden floor ("every part of the map must be explored", the user, 2026-12-29): Bernard gives its lift's ring for the line of the poem of secrets, and only the ring's wearer
    // sees the button that leads down there (`chart::climbing::ring_on`). (The poem is read out of the pack, too, by whoever has picked it up: `loot::books`.)
    Objective {
        optional: true,
        braves: true,
        needs: Some(&TOWER_ON),
        ..plain("read the poem of secrets on the Arcane Tower's second floor", "WLD_Main_A", Goal::Use(SECRET_POEM), Done::Either(&Done::Flag(SECRET_KNOWN), &Done::Held(SECRET_POEM)))
    },
    Objective {
        optional: true,
        prefer: POEMS_TOLD.0,
        avoid: POEMS_TOLD.1,
        needs: Some(&Done::Both(&Done::Flag(SECRET_KNOWN), &Done::On(BERNARD_SERVES, BERNARD))),
        ..plain("ask Bernard for the ring of the Arcane Tower's lift", "WLD_Main_A", Goal::Talk(BERNARD), Done::Held(LIFT_RING))
    },
    Objective {
        optional: true,
        braves: true,
        needs: Some(&Done::Held(LIFT_RING)),
        ..plain("open Lenore's chest on the Arcane Tower's hidden floor", "WLD_Main_A", Goal::Empty(LENORES_CHEST), Done::Opened(LENORES_CHEST))
    },
    // Derryth Bonecloak, the colony's trader (Act1_UND_MushroomHunter.txt): her husband Baelen died in the bibberbang (dead in this run
    // by 2026-12-18), and she is told (the journal's "ReportedToDerryth_BaelenIsDead", its experience). Where he lives, she is only heard
    // out (the journal's "TalkedToDerryth"): his rescue from the field is left out (see above).
    Objective {
        optional: true,
        prefer: DERRYTH_HEARD.0,
        avoid: DERRYTH_HEARD.1,
        needs: Some(&Done::Dead(BAELEN)),
        ..plain(
            "tell Derryth Bonecloak that Baelen is dead",
            "WLD_Main_A",
            Goal::Talk(DERRYTH),
            Done::Either(&Done::Step("UND_MushroomHunter", "ReportedToDerryth_BaelenIsDead"), &Done::Dead(DERRYTH)),
        )
    },
    Objective {
        optional: true,
        prefer: DERRYTH_HEARD.0,
        avoid: DERRYTH_HEARD.1,
        ..plain(
            "hear Derryth Bonecloak out on her husband",
            "WLD_Main_A",
            Goal::Talk(DERRYTH),
            Done::Either(&Done::Step("UND_MushroomHunter", "TalkedToDerryth"), &Done::Either(&Done::Dead(DERRYTH), &Done::Dead(BAELEN))),
        )
    },
    // The mushrooms given, the draught he makes of them is drunk (the journal's "AskedToDrink", then "ToldAboutRing"). The sound of its
    // saving throws: a passive Constitution one (poisoned for ten rounds), a Wisdom or Intelligence one (madness for five turns), and
    // a third of three kinds of resolve; failures are debuffs that pass and a bite of psychic harm, the power is learned whatever the dice.
    Objective {
        optional: true,
        prefer: DRAUGHT_HEARD.0,
        avoid: DRAUGHT_HEARD.1,
        undo: &[OMELUUM_HOSTILE],
        needs: Some(&Done::Either(&Done::Flag(MUSHROOMS_GIVEN), &Done::Both(&Done::Held(ANY_TONGUE), &Done::Held(ANY_TIMMASK)))),
        ..plain("give Omeluum his mushrooms and drink his draught", "WLD_Main_A", Goal::Talk(OMELUUM), Done::Step("GLO_Tadpole", "ToldAboutRing"))
    },
    // The ring he offers against the elder brain (the journal's "GotTheRing"): had for the tale of the nautiloid or a debt, never for
    // gold (the camp's supplies are bought with it) and never by a threat.
    Objective {
        optional: true,
        prefer: RING_HEARD.0,
        avoid: RING_HEARD.1,
        undo: &[OMELUUM_HOSTILE],
        needs: Some(&Done::Step("GLO_Tadpole", "ToldAboutRing")),
        ..plain("ask Omeluum for the Ring of Mind-Shielding", "WLD_Main_A", Goal::Talk(OMELUUM), Done::Either(&Done::Held(RING_OF_MIND_SHIELDING), &Done::Step("GLO_Tadpole", "GotTheRing")))
    },
];

/// Nere's head carried to Spaw: after all that Grymforge holds. (Taken off the body, it was brought to the colony by the map in the middle of the looting, and every
/// step left at Grymforge was given up one by one, no way leading back: 2026-12-22.)
pub(crate) const HEAD: &[Objective] = &[
    // Nere's head, which the patch of `act1::after` has the party take off his body at Grymforge (Act1_UND_MyconidRevenge.txt:5-12): carried
    // to Spaw once it is held (the journal's UND_MyconidRevenge "Rewarded", 60 experience at level 4; BG3_Act1_SavegamePatches.txt:429).
    Objective {
        optional: true,
        prefer: NERE_HEAD_HEARD.0,
        avoid: NERE_HEAD_HEARD.1,
        undo: &[MYCONIDS_HOSTILE],
        needs: Some(&Done::Held(NERE_HEAD)),
        ..plain("bring Nere's head to Sovereign Spaw", "WLD_Main_A", Goal::Talk(SPAW), Done::Step("UND_MyconidRevenge", "Rewarded"))
    },
];

/// Glut, the brooding sovereign, last of a circle the duergar slew (Act1_UND_MyconidCircle_BroodingMyconid.txt; dialog
/// UND_MyconidCircle_BroodingSovereign).
const GLUT: &str = "S_UND_Myconid_BroodingSovereign_82af0858-d739-4c9d-84c8-5e6760e22e46";
/// Set while Glut follows the party ("Invite Glut to your party.": `AddPartyFollower`, BroodingMyconid.txt:166-169).
pub(in crate::play::story::walkthrough) const GLUT_FOLLOWS: &str = "UND_MyconidCircle_BroodingSovereign_State_InParty_a2571718-2bbd-48f7-8ea6-d3ef4c5b5210";
/// Set once Glut has seen the lone duergar dead (BroodingMyconid.txt:436-517: Gekh's body before his eyes, or within 20 m of it).
const GLUT_SAW_DUERGAR: &str = "UND_MyconidCircle_BroodingSovereign_State_SawDuergar_3ed49391-a703-466c-819e-1c1a5c10c6d9";
/// Set when his war on Spaw is refused (the journal's UND_BroodingSovereign "RefusedCircle", its experience): he grows and turns on
/// the party, and is put down.
const GLUT_REFUSED: &str = "UND_BroodingSovereign_State_RefusedCircle_d0237569-b266-24c9-60f8-06eda3131892";
/// Set when the party agrees to kill Spaw for him ("Why not. Spaw's time is done."): never wished, and loaded back.
const CIRCLE_WIPE_TAKEN: &str = "UND_MyconidCircle_BroodingSovereign_Quest_AcceptedCircleWipe_279e0906-6562-4542-9799-8ca79175f2be";
/// The area of the sovereign's refuge behind the guardian gate that Spaw opens as the reward (Act1_UND_MyconidCircle.txt:497-504:
/// stood in, it gives the journal's "GotReward", its experience).
const SPAWS_REFUGE: &str = "S_UND_MyconidCircle_RewardOwnershipArea_398fe91d-40ef-4021-a0e9-3ace2abd87ec";
/// The Dark Justiciar's diary in Grymforge, which tells of the spirit's amulet (Act1_UND_MonkAmulet.txt:47; objects/WLD_Main_A.txt:2898).
const JUSTICIAR_DIARY: &str = "S_UND_MonkAmulet_JusticiarDiary_46463c1a-06ab-4896-9012-abc446c7178a";
/// Set once the diary was read (the journal's UND_MonkAmulet "ReadJusticiarDiary", its experience); `loot::books` reads what is carried.
const DIARY_READ: &str = "UND_MonkAmulet_State_ReadJusticiarDiary_45870142-6295-4b60-9fe5-795b56624d33";
/// What Glut is told to have him follow to the duergar's bodies (his greeting "it is time. we take death to the duergar", or the
/// first one, "the Rot still spreads"): asked along, never dismissed or sent off.
const GLUT_ASKED_ALONG: (&[&str], &[&str]) = (
    &["invite glut to your party", "an enemy of the duergar is a friend", "very well - you may join me"],
    &["dismiss glut", "don't need your help", "not travelling with", "spaw's time is done", "make it worth my while", "<i>leave.</i>"],
);
/// What Glut is answered once he has seen them dead ("there may be no Spaw. eliminate the other Sovereign"): refused, which is the
/// journal's "RefusedCircle" and his attack; never the wiping out of Spaw's circle, nor the long way round its questions.
const GLUT_REFUSAL: (&[&str], &[&str]) =
    (&["i'll have no part of this", "no part of this", "let me give it to you"], &["spaw's time is done", "make it worth my while", "you'd turn on spaw", "dismiss glut", "invite glut"]);

/// The Underdark's last side matters, after the surface's (see the module's text).
pub(crate) const LATE: &[Objective] = &[
    // Avenge Glut's Circle (bg3.wiki; BroodingMyconid.txt): the duergar fell before Glut saw them, and he asked to be shown their bodies
    // (the journal's "AcceptedEscort"). He is asked along (rested first: the end of it is his fight), walked to Gekh's body, then refuses
    // the party nothing but Spaw's death; that is refused, and he is put down. Spaw and the colony stay friends; whoever agrees to his war
    // is loaded back.
    Objective {
        optional: true,
        rested: true,
        prefer: GLUT_ASKED_ALONG.0,
        avoid: GLUT_ASKED_ALONG.1,
        undo: &[CIRCLE_WIPE_TAKEN, MYCONIDS_HOSTILE],
        needs: Some(&Done::Flag(DUERGAR_SLAIN)),
        ..plain("ask Glut along to see the duergar dead", "WLD_Main_A", Goal::Talk(GLUT), Done::Either(&Done::Flag(GLUT_FOLLOWS), &Done::Either(&Done::Flag(GLUT_SAW_DUERGAR), &Done::Dead(GLUT))))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(GLUT_FOLLOWS)),
        ..plain("show Glut the lone duergar's body", "WLD_Main_A", Goal::Reach(GEKH, 5.0), Done::Either(&Done::Flag(GLUT_SAW_DUERGAR), &Done::Dead(GLUT)))
    },
    Objective {
        optional: true,
        prefer: GLUT_REFUSAL.0,
        avoid: GLUT_REFUSAL.1,
        undo: &[CIRCLE_WIPE_TAKEN, MYCONIDS_HOSTILE],
        needs: Some(&Done::Flag(GLUT_SAW_DUERGAR)),
        ..plain("refuse Glut his war on Spaw's circle", "WLD_Main_A", Goal::Talk(GLUT), Done::Either(&Done::Flag(GLUT_REFUSED), &Done::Dead(GLUT)))
    },
    Objective {
        optional: true,
        focus: &[GLUT],
        undo: &[CIRCLE_WIPE_TAKEN, MYCONIDS_HOSTILE],
        needs: Some(&Done::Flag(GLUT_REFUSED)),
        ..plain("put down Glut, who turned on the party", "WLD_Main_A", Goal::Attack(GLUT), Done::Dead(GLUT))
    },
    // Defeat the Duergar Intruders: Spaw told of their fall opens the guardian gate to its refuge, with a long-dead drow scholar inside;
    // standing in it is the quest's last step.
    Objective {
        optional: true,
        needs: Some(&Done::Flag(SPAW_REWARD_TOLD)),
        ..plain("reach Sovereign Spaw's refuge behind the guardian gate", "WLD_Main_A", Goal::Reach(SPAWS_REFUGE, 4.0), Done::Step("UND_MyconidCircle", "GotReward"))
    },
    // Help the Spirit of the Amulet: its first step, the diary read (taken, and read by the books' reading).
    Objective {
        optional: true,
        ..plain("take the Dark Justiciar's diary in Grymforge", "WLD_Main_A", Goal::Take(JUSTICIAR_DIARY), Done::Either(&Done::Flag(DIARY_READ), &Done::Held(JUSTICIAR_DIARY)))
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as the game shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect()
    }

    #[test]
    fn derryth_is_told_of_baelen_first() {
        // (The options of 2026-12-18, live.)
        let options = offered(&["What are you doing down here?", "I met him in a field of deadly mushrooms. He died there.", "Show me your wares.", "Leave."]);
        assert_eq!(choose(&options, DERRYTH_HEARD.0, DERRYTH_HEARD.1), Some(1));
    }

    #[test]
    fn bernard_hears_the_plays_line_and_no_wrong_one() {
        let riddle = offered(&[
            "'Or art thou friend, a rescue from my lonely wake?'",
            "Out of my way. I'm not interested in riddles.",
            "I'm a friend. I come in peace.",
            "I'm not foul or contemptuous, but I <i>am </i>a foe.",
            "<i>Attack it while it waits for an answer.</i>",
        ]);
        assert_eq!(choose(&riddle, BERNARD_HEARD.0, BERNARD_HEARD.1), Some(0));
        // (Without the play read the line is not offered: none of the rest is wished for.)
        let wrong = &riddle[1..];
        assert!(wrong.iter().all(|a| !BERNARD_HEARD.0.iter().any(|p| a.text.to_lowercase().contains(p))));
    }

    #[test]
    fn glut_is_asked_along_and_never_dismissed() {
        // (His greeting once he joined and was sent home, UND_MyconidCircle_BroodingSovereign 4986f907.)
        let greeting = offered(&["<i>Dismiss Glut.</i>", "It's already done - the duergar are dead.", "<i>Invite Glut to your party.</i>", "<i>Leave.</i>"]);
        assert_eq!(choose(&greeting, GLUT_ASKED_ALONG.0, GLUT_ASKED_ALONG.1), Some(2));
        // (Its first one, f2999304, where he was declined before.)
        let first = offered(&[
            "The duergar are already dead.",
            "It will be dangerous. You appear ill-equipped.",
            "Join me? That depends - can you make yourself useful?",
            "Join me. An enemy of the duergar is a friend to me.",
            "I don't need your help.",
            "I'm not travelling with some overgrown mushroom.",
            "<i>Leave.</i>",
        ]);
        assert_eq!(choose(&first, GLUT_ASKED_ALONG.0, GLUT_ASKED_ALONG.1), Some(3));
    }

    #[test]
    fn glut_is_refused_spaws_death() {
        // (After "eliminate the other Sovereign", 77799642: Spaw alive, no paladin.)
        let asked = offered(&[
            "You'd turn on Spaw, who gave you shelter?",
            "Make it worth my while.",
            "Why not. Spaw's time is done.",
            "I'll have no part of this.",
            "If you're so eager for blood, Glut, then let me give it to you.",
        ]);
        assert_eq!(choose(&asked, GLUT_REFUSAL.0, GLUT_REFUSAL.1), Some(3));
        // (Without the plain refusal, the other one, never the war.)
        let other = offered(&["Why not. Spaw's time is done.", "If you're so eager for blood, Glut, then let me give it to you."]);
        assert_eq!(choose(&other, GLUT_REFUSAL.0, GLUT_REFUSAL.1), Some(1));
    }

    #[test]
    fn late_needs_what_it_says() {
        assert!(LATE.iter().all(|o| o.optional && o.level == "WLD_Main_A"));
        assert!(LATE.iter().filter(|o| matches!(o.goal, Goal::Talk(t) | Goal::Attack(t) if t == GLUT)).all(|o| o.undo.contains(&CIRCLE_WIPE_TAKEN)));
    }
}
