//! The first act's side quests of the Underdark that are done among the myconids: past their sentinel, Sovereign Spaw's errand
//! against the duergar (and the antidote off the lone duergar's body for the poisoned gnome on Spaw's platform), the head of Nere
//! brought back to Spaw, and Omeluum's draught against the tadpole (Act1_UND_MyconidCircle*.txt, Act1_UND_LoneDuergar.txt,
//! Act1_UND_MyconidRevenge.txt, Act1_UND_SocietyOfBrilliance.txt). All of it is optional: each step stands aside when what it needs
//! does not hold, and is given up when nothing comes of it.
//!
//! Left out on purpose, each for the harm it does (research of 2026-12-18, the dialogs read from the game's own files):
//! Glut, the brooding sovereign, whose talk after the duergar's fall turns on the party whatever is answered but the one that
//! takes his side against Spaw; the mushroom picker Baelen, in a field of exploding bibberbang that the party cannot be walked
//! through; the Kuo-toa god, whose temple lies in a land above the party's level at this stretch and whose talk is a fight where a
//! roll fails.

use super::super::*;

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
/// Nere's head, the item taken off his body (Act1_UND_MyconidRevenge.txt:5).
const NERE_HEAD: &str = "S_UND_MyconidRevenge_NereHead_ac566f0d-9a24-4b91-a703-af913494ef0b";
/// Blurg the hobgoblin, the Society of Brilliance's scholar, who sends for Omeluum (the shops' name for him; the story's goals name him
/// `S_UND_SocietyOfBrilliance_Hobgoblin`, the same GUID: Act1_UND_SocietyOfBrilliance.txt:5-13, GLO_SocietyOfBrilliance.txt:5).
const BLURG: &str = "S_GLO_SocietyOfBrilliance_Hobgoblin_db424bf6-81ad-463d-8974-f73f1df5af09";
/// Omeluum, the mind flayer of the Society (GLO_SocietyOfBrilliance.txt:4).
const OMELUUM: &str = "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53";
/// The Tongue of Madness he asks for, one of the Arcane Tower's mushrooms (objects/WLD_Main_A.txt:5360).
const TONGUE_OF_MADNESS: &str = "S_UND_ArcaneTower_TongueOfMadness_000_820e3e06-58f0-4563-9040-3c463308d2e5";
/// The Timmask spore he asks for, another of them (objects/WLD_Main_A.txt:5139).
const TIMMASK_SPORE: &str = "S_UND_ArcaneTower_TimmaskSpore_000_7cce6b6c-704a-410c-8246-e7b49d5de550";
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
        "a mind flayer infected me with a tadpole",
        "explain the whole story",
        "stifle your revulsion",
        "relax and let omeluum",
        "the myconids wouldn't appreciate",
        "tell blurg about the tadpole",
        "can i talk to omeluum again",
    ],
    &["never mind", "nothing to do with you", "attack", "die", "i'd rather not", "i'd never trust", "not refraining", "you'll die", "not your business", "slaves"],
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
    // The two mushrooms of the Arcane Tower (objects/WLD_Main_A.txt:5360, 5139; "be cautious: those that have taken root are quite
    // dangerous", he says): each is picked up, or already given.
    Objective {
        optional: true,
        needs: Some(&Done::Flag(OMELUUM_SEARCHED)),
        ..plain("pick the Tongue of Madness at the Arcane Tower", "WLD_Main_A", Goal::Take(TONGUE_OF_MADNESS), Done::Either(&Done::Held(TONGUE_OF_MADNESS), &Done::Flag(MUSHROOMS_GIVEN)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Flag(OMELUUM_SEARCHED)),
        ..plain("pick the Timmask spore at the Arcane Tower", "WLD_Main_A", Goal::Take(TIMMASK_SPORE), Done::Either(&Done::Held(TIMMASK_SPORE), &Done::Flag(MUSHROOMS_GIVEN)))
    },
    // The mushrooms given, the draught he makes of them is drunk (the journal's "AskedToDrink", then "ToldAboutRing"). The sound of its
    // saving throws: a passive Constitution one (poisoned for ten rounds), a Wisdom or Intelligence one (madness for five turns), and
    // a third of three kinds of resolve; failures are debuffs that pass and a bite of psychic harm, the power is learned whatever the dice.
    Objective {
        optional: true,
        prefer: DRAUGHT_HEARD.0,
        avoid: DRAUGHT_HEARD.1,
        undo: &[OMELUUM_HOSTILE],
        needs: Some(&Done::Either(&Done::Flag(MUSHROOMS_GIVEN), &Done::Both(&Done::Held(TONGUE_OF_MADNESS), &Done::Held(TIMMASK_SPORE)))),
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
