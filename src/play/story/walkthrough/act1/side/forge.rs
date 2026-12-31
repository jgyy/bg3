//! The first act's side quests of the Adamantine Forge and the rubble in Grymforge (Act1_UND_AdamantineForge.txt,
//! Act1_UND_DuergarCamp_FearfulRothe.txt, Act1_UND_FurnaceSearch.txt, Act1_UND_LoneDuergar.txt).
//!
//! What is done: Sergeant Thrinn's boots are handed back (where the party still has them and she lives), Herdmaster Skarjall is heard out,
//! his deep rothe are talked round and set at the rubble that bars the way on (the party breaks it itself where they do not), and the
//! party comes to the forge's hall (the journal's "Reach the Adamantine Forge", and the place's discovery), and its two mithral veins are
//! broken for their ore.
//!
//! A campaign played for its quests works the forge as well ([`WORKED`]): the party crosses the lava to its waypoint, casts the mace of the one mould that lies by it, and beats Grym, the
//! adamantine golem its lava valve calls (`UND_AdamantineForge_State_GolemSpawned` in Act1_UND_AdamantineForge.txt), under its own hammer, as the branches do (`branches::forge`). The
//! forge's levers and its valve are left alone by the explorer on purpose (`explore::tinker`: `adamantineforge`, `lavavalve`).
//!
//! The masterwork weapon of the Blighted Village is `act1::masterwork`'s.

use super::super::super::branches::forge::{ANCIENT_FORGE, BY_IT, MACE_MOULD, MOULD, ORE, ORE_KIND, VEINS};
use super::super::*;
use super::underdark::GLUT_FOLLOWS;
use crate::play::story::gear::forge::{GRYM, TO_THE_CAVE};
use crate::play::story::strikes::gap::OVER_LAVA;

/// Herdmaster Skarjall, the duergar who whips the deep rothe at the rubble.
const SKARJALL: &str = "S_UND_FearfulRothe_Guard_001_90780cde-9241-478f-83a8-58a4a7d151fe";
/// The deep rothe whose talk decides what is done with the rubble (the first of his two).
const ROTHE: &str = "S_UND_FearfulRothe_Rothe_001_d7536f2a-ef68-42af-8834-c6fd53a91962";
/// The rubble that bars the way from the herdmaster's gallery to the forge.
const RUBBLE: &str = "S_UND_FearfulRothe_Rubble_0267bd2f-2e17-47f8-94e4-1d89c32e6846";
/// The forge's crucible, in the forge's hall (struck by no one: only come near).
const FORGE: &str = "S_UND_AdamantineForge_Forge_7a42a62c-0352-4f94-bf72-b3809cc83a1d";
/// Sergeant Thrinn, who lost her boots, at the cave-in of the duergar's camp.
const THRINN: &str = "S_UND_DuergarGuardSergeant_0aeb5411-5f13-4263-acb0-87f0689de2e5";
/// Her boots, which the injured gnome of the myconids' circle has.
pub(crate) const BOOTS: &str = "S_UND_MyconidCircle_BootsOfSpeed_fca76ec8-f3dd-446c-bd69-dc2f6ccca285";

/// Set in the herdmaster's talk once he has told of the rothe and the rubble.
const LEARNED_PROBLEM: &str = "UND_FearfulRothe_Event_LearnedAboutProblem_d82a1877-b5d7-4b4f-9649-c11208df4743";
/// Set in the rothe's talk once they are won over to work at the rubble.
const ROTHE_AT_RUBBLE: &str = "UND_FearfulRothe_Event_ConvincedRotheToAttackRubble_ebc87a42-dffd-431a-adc8-5ad57f95f8cf";
/// Set once they are won over (the same turn, as the script keeps it).
const ROTHE_AT_RUBBLE_STATE: &str = "UND_FearfulRothe_State_ConvincedRotheToAttackRubble_1f26371b-dbc7-0dcc-123b-3d3b6b06cc0f";
/// Set in the rothe's talk where the roll failed: the rothe fall on the party, and the duergar after them (the save before is loaded).
const ROTHE_FAILED: &str = "UND_FearfulRothe_Event_FailedToPersuadeRothe_b5d92fd4-4314-4f61-b83c-16ead7e6457b";
/// Set once the rubble is destroyed, by the rothe or by the party.
const RUBBLE_DESTROYED: &str = "UND_FearfulRothe_State_RubbleDestroyed_f20c21ab-db2f-495d-ad0c-986187ec0570";
/// Set once the party has seen the forge (the trigger by it: the journal's "Reach the Adamantine Forge"; the journal's "passed the rubble" is the same flag).
const SAW_FORGE: &str = "UND_AdamantineForge_Knows_SawForge_c29d5e4c-39a5-4ec0-8fe7-03e3a426fe96";
/// Thrinn was given her boots back, paid for or not: the journal's entries that end "Find the Missing Boots". (The flag her talk sets is the talk's own, and no more to be read after it.)
const BOOTS_GIVEN: Done = Done::Either(&Done::Step("UND_LoneDuergar", "GaveBoots_Reward"), &Done::Step("UND_LoneDuergar", "GaveBoots_NoReward"));

/// The way past the rubble is open: it is destroyed, or the party has been through to the forge.
const RUBBLE_PAST: Done = Done::Either(&Done::Flag(RUBBLE_DESTROYED), &Done::Flag(SAW_FORGE));
/// The rothe are won over to work at the rubble (set in their talk; either flag shows it).
const ROTHE_WON: Done = Done::Either(&Done::Flag(ROTHE_AT_RUBBLE), &Done::Flag(ROTHE_AT_RUBBLE_STATE));
/// The talk with the herdmaster is no more to be had or no more needed: he told of the rubble, the way is open, or he is dead.
const HERDMASTER_HEARD: Done = Done::Either(&RUBBLE_PAST, &Done::Either(&Done::Flag(LEARNED_PROBLEM), &Done::Dead(SKARJALL)));
/// The rothe are won over, or the rubble is past (a talk lost to the rothe's roll is taken back by `undo`, not counted done).
const ROTHE_SETTLED: Done = Done::Either(&RUBBLE_PAST, &ROTHE_WON);
/// Thrinn has her boots or is dead (the party's fight at the cave-in kills her where it is fought on the side of the gnomes).
const BOOTS_SEEN_TO: Done = Done::Either(&BOOTS_GIVEN, &Done::Dead(THRINN));

/// The herdmaster is asked what the whipping is for (bg3.wiki, Get Past the Rubble: Skarjall's "why" check shows the adamantine slag), and never
/// told the rothe deserve it (that has him whip them harder and sets the rothe on the duergar by themselves).
const HERDMASTER_ANSWERS: (&[&str], &[&str]) = (
    &["what's going on", "what is going on", "what are you doing", "what's the problem", "what is the problem", "why are you"],
    &["deserve", "harder", "whip them", "hit them", "teach them", "beat them", "attack", "kill"],
);
/// What the rothe are told (bg3.wiki, Get Past the Rubble, the words of the options): to do as they were told and clear the rubble, or to
/// breathe and keep calm (a roll of ten or fifteen, the first with the tongue of animals, the last two without it); never to strike, never
/// to be told to turn on their masters ("give in to your rage" is the answer that sets them on the duergar first, and is shut out by the
/// dialog's own rule against giving in).
const ROTHE_ANSWERS: (&[&str], &[&str]) = (&["remove the rubble", "made to serve", "breathe. focus", "display your palms", "meet its eyes"], &["hit the roth", "whip", "avenge", "rage", "strike"]);
/// Thrinn is told where the boots were found, and takes them. (Not whatever names the boots: "Forget the boots" ends it, and a slave is not to be blamed for them.)
const THRINN_ANSWERS: (&[&str], &[&str]) = (
    &["give her the gnome's boots", "nabbed these boots", "your boots", "found your", "brought your"],
    &["forget the boots", "don't have them", "a slave stole", "prepare for a fight", "attack", "kill", "keep them", "keep the boots", "steal"],
);

/// The step that ends "Find the Missing Boots".
pub(crate) const BOOTS_BACK: &str = "give the missing boots back to Sergeant Thrinn";

/// Sergeant Thrinn's boots handed back (before the cave-in's fight, in which she falls).
pub(crate) const BOOTS_LINE: &[Objective] = &[
    // Find the Missing Boots (Act1_UND_LoneDuergar.txt: `UND_DuergarGuardSergeant_GaveBoots` is set in Thrinn's talk, the reward is her choice of the
    // Bracing Band or the Kushigo armour, bg3.wiki). Done only while the party still carries the boots the myconids' injured gnome gave (`needs`).
    // (Thrinn stands with Nere's guards and falls in the fight at the cave-in once the party has taken the gnomes' side: this line therefore
    // stands before the elder Brithvar's offer, see `act1::after`.)
    Objective { optional: true, needs: Some(&Done::Held(BOOTS)), prefer: THRINN_ANSWERS.0, avoid: THRINN_ANSWERS.1, ..plain(BOOTS_BACK, "WLD_Main_A", Goal::Talk(THRINN), BOOTS_SEEN_TO) },
];

/// The journey by the map to the forge's own waypoint, once one of the party has stepped over the lava to it.
pub(crate) const ACROSS: &str = "join whoever crossed to the Ancient Forge by the map";

/// The adamantine chest on an island of the lava cave west of the forge (its lock gives way to the thieves' tools at 20, bg3.wiki, Help the Cursed Monk; the key lies elsewhere), and how
/// near it the cave's ledge is, in metres, at which the platform's rim across the lava is not yet.
const MONKS_CHEST: (&str, f64) = ("S_UND_MonkAmulet_AdamantineChest_5b55442a-cf8d-4c4b-aacd-2079f5648bd5", 54.6);
/// How near the chest the party stands on its own bank of the lava, in metres.
const ITS_BANK: f64 = 18.5;
/// The amulet with the mad monk's spirit in it.
pub(crate) const MONKS_AMULET: &str = "S_UND_MonkAmulet_Amulet_de2ea5a9-943a-4794-9ef7-208be7747178";
/// The spirit has asked to be brought to its daughter.
pub(crate) const MONK_ASKED: &str = "UND_MonkAmulet_Event_OfferedQuest_1226f854-c4f6-af9f-6863-e7c3d013647f";
/// The amulet was had, or its spirit heard.
const AMULET_HAD: Done = Done::Either(&Done::Held(MONKS_AMULET), &Done::Flag(MONK_ASKED));
/// Nothing more is to be fetched from the monk's cave: the amulet is had, or one of the steps to it given up.
const CAVE_OVER: Done = Done::Either(&AMULET_HAD, &Done::Either(&Done::GivenUp(TAKES_AMULET), &Done::GivenUp(OVER_LAVA)));
/// The steps through the monk's cave that are taken again wherever the party was set down meanwhile, until nothing more is to be fetched there. (Its elemental beaten, the party was parted by
/// the lava and gathered by the map; the ways in were done with, and it left the land without the amulet, 2026-12-31.)
pub(crate) const INTO_THE_CAVE: [&str; 2] = [TO_THE_CAVE, OVER_LAVA];
/// The lava elemental about the chest with it, which comes out on the stone to whoever it sees.
const LAVA_ELEMENTAL: &str = "S_UND_KethericCity_LavaElemental_1c47b089-3e59-41ca-a300-47dfd941b5a0";
/// The step that beats it.
pub(crate) const BEATS_ELEMENTAL: &str = "beat the lava elemental by the monk's chest";
/// The step that takes the amulet.
pub(crate) const TAKES_AMULET: &str = "take the monk's amulet out of its chest";

/// The casting that calls Grym, and the fight with him.
pub(crate) const CASTS: &str = "cast the mace at the Adamantine Forge and beat Grym";

/// The step that picks up what the forge cast.
pub(crate) const TAKES_MACE: &str = "take the mace cast at the Adamantine Forge";

/// The hunt of the animated armours by the forge's waypoint.
pub(crate) const ARMOURS: &str = "strike down the armours that walk by the Ancient Forge";

/// Whether Grym lies dead.
const GRYM_DEAD: Done = Done::Dead(GRYM);

/// The forge worked by a campaign played for its quests, after Nere's matter: as the branches work it (see `branches::forge::GROWTH`, tried twice), for the quest and the 875 experience of a
/// boss of the tenth level. (The party left Grymforge with the forge unseen and no walk to it, short of the level the cursed lands ask, 2026-12-25.)
pub(crate) const WORKED: &[Objective] = &[
    // (Not while Glut goes with the party, who will not have it leave the Underdark and speaks up against the journey.)
    Objective {
        optional: true,
        with: &[LAEZEL],
        needs: Some(&Done::Unset(GLUT_FOLLOWS)),
        ..plain("step over the lava to the Ancient Forge's waypoint", "WLD_Main_A", Goal::Vanish(&ANCIENT_FORGE), Done::Either(&Done::Waypoint(ANCIENT_FORGE.waypoint), &GRYM_DEAD))
    },
    Objective {
        optional: true,
        once: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ..plain(ACROSS, "WLD_Main_A", Goal::Travel(ANCIENT_FORGE.waypoint), Done::Either(&Done::AllNear(ANCIENT_FORGE.shrine, BY_IT), &Done::Either(&MOULD, &GRYM_DEAD)))
    },
    Objective {
        optional: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ..plain("take the mace's mould by the Ancient Forge", "WLD_Main_A", Goal::Take(MACE_MOULD), Done::Either(&MOULD, &GRYM_DEAD))
    },
    Objective {
        optional: true,
        needs: Some(&MOULD),
        ..plain("break the mithral vein by the Ancient Forge", "WLD_Main_A", Goal::Attack(VEINS[1]), Done::Either(&Done::Either(&ORE, &Done::Destroyed(VEINS[1])), &GRYM_DEAD))
    },
    Objective { optional: true, needs: Some(&Done::Destroyed(VEINS[1])), ..plain("pick up the mithral ore by the Ancient Forge", "WLD_Main_A", Goal::Take(ORE_KIND), Done::Either(&ORE, &GRYM_DEAD)) },
    // (Four suits of armour that walk stand thirty metres from the shrine, enemies all, forty points a head at the fourth level: no step led to them, and the hunt over the land came late, if at
    // all. "edit code to faster hit level 6 getting close", the user, 2026-12-30.)
    Objective {
        optional: true,
        needs: Some(&Done::Waypoint(ANCIENT_FORGE.waypoint)),
        ground: Ground::Around(ANCIENT_FORGE.shrine, 50.0),
        ..plain(ARMOURS, "WLD_Main_A", Goal::Hunt, Done::GivenUp(ARMOURS))
    },
    Objective { optional: true, rested: true, needs: Some(&Done::Both(&MOULD, &ORE)), ..plain(CASTS, "WLD_Main_A", Goal::Forge, GRYM_DEAD) },
    // (The hammer that felled him struck the ore as well: the journal pays 120 for taking the mace.)
    Objective { optional: true, needs: Some(&GRYM_DEAD), ..plain(TAKES_MACE, "WLD_Main_A", Goal::Forge, Done::Step("UND_AdamantineForge", "ItemPickedUp")) },
    // Help the Cursed Monk (Act1_UND_MonkAmulet.txt): while the platform is up, as it is again once its lever is pulled after Grym's fight, the cave with the amulet is a jump off its rim. A lava elemental
    // roams there. The amulet is carried, not worn, and its spirit heard out (`dialog::scenes`). (Written from the game's own ground and data, 2026-12-28, and not yet seen in the game.)
    // (After a night's rest: gone over to straight from Grym, spent and hurt, the party was beaten by the elemental, 2026-12-30.)
    Objective {
        optional: true,
        rested: true,
        needs: Some(&Done::Both(&Done::PartyLevel(6), &Done::Both(&Done::Waypoint(ANCIENT_FORGE.waypoint), &Done::Unset(MONK_ASKED)))),
        ..plain(TO_THE_CAVE, "WLD_Main_A", Goal::Forge, Done::Either(&Done::AllNear(MONKS_CHEST.0, MONKS_CHEST.1), &CAVE_OVER))
    },
    Objective {
        optional: true,
        // (No night's rest once the first of them is over: singed by the lava, one had all four of them sent to camp from both sides of it, 2026-12-31.)
        sleepless: true,
        needs: Some(&Done::AllNear(MONKS_CHEST.0, MONKS_CHEST.1)),
        ..plain(OVER_LAVA, "WLD_Main_A", Goal::Forge, Done::Either(&Done::AllNear(MONKS_CHEST.0, ITS_BANK), &CAVE_OVER))
    },
    // (The elemental in the lava about the chest is met by all four at once, and by nobody before the rest of the party is over the gap: 66 hit points, which it has back out of the lava.)
    Objective {
        optional: true,
        sleepless: true,
        focus: &[LAVA_ELEMENTAL],
        needs: Some(&Done::Near(MONKS_CHEST.0, ITS_BANK)),
        ..plain(BEATS_ELEMENTAL, "WLD_Main_A", Goal::Attack(LAVA_ELEMENTAL), Done::Either(&Done::Dead(LAVA_ELEMENTAL), &AMULET_HAD))
    },
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&Done::Near(MONKS_CHEST.0, ITS_BANK), &Done::Either(&Done::Dead(LAVA_ELEMENTAL), &Done::GivenUp(BEATS_ELEMENTAL)))),
        ..plain(TAKES_AMULET, "WLD_Main_A", Goal::Take(MONKS_AMULET), AMULET_HAD)
    },
    // (No way of the map leads off the cave but its waypoints. Not before the amulet is had or given up.)
    Objective {
        optional: true,
        needs: Some(&Done::Both(&Done::Near(MONKS_CHEST.0, MONKS_CHEST.1), &CAVE_OVER)),
        ..plain("come back from the monk's cave by the map", "WLD_Main_A", Goal::Travel(ANCIENT_FORGE.waypoint), Done::AllNear(ANCIENT_FORGE.shrine, BY_IT))
    },
];

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // Get Past the Rubble (Act1_UND_DuergarCamp_FearfulRothe.txt): the herdmaster is heard out first, then the rothe are talked round (a roll: the
    // cleric's guidance on it, the save before is loaded where it fails, `UND_FearfulRothe_Event_FailedToPersuadeRothe`), and they break the
    // rubble themselves. The duergar then fall on the party (`RubbleDestroyedAndRotheCalm`: the rothe and the party against the herdmaster
    // and his two guards, a level of five at the most each, Explorer's thirty-odd points of life for the herdmaster); the fight is the
    // combat's own, a long rest before it if the party is worn.
    Objective {
        optional: true,
        prefer: HERDMASTER_ANSWERS.0,
        avoid: HERDMASTER_ANSWERS.1,
        ..plain("hear the herdmaster out about his rothe and the rubble", "WLD_Main_A", Goal::Talk(SKARJALL), HERDMASTER_HEARD)
    },
    Objective {
        optional: true,
        rested: true,
        guided: true,
        focus: &[SKARJALL],
        prefer: ROTHE_ANSWERS.0,
        avoid: ROTHE_ANSWERS.1,
        undo: &[ROTHE_FAILED],
        ..plain("talk the herdmaster's rothe into clearing the rubble", "WLD_Main_A", Goal::Talk(ROTHE), ROTHE_SETTLED)
    },
    // (Where nothing came of the rothe, the rubble is broken by the party: `strikes::breach` casts thunder at it if one of them knows it, else
    // struck with the weapons where that harms it, else given up. The herdmaster's group takes it for an attack all the same.)
    Objective { optional: true, rested: true, focus: &[SKARJALL], ..plain("break the rubble that bars the way to the forge", "WLD_Main_A", Goal::Attack(RUBBLE), RUBBLE_PAST) },
    // The journal's "Reach the Adamantine Forge" (`EnteredTrigger` of `S_UND_AdamantineForge_NearForge` sets `UND_AdamantineForge_Knows_SawForge`
    // and gives the quest step, Act1_UND_AdamantineForge.txt, Act1_UND_FurnaceSearch.txt): the party stands by the crucible and uses nothing there.
    // (Only once the rubble is past: before it no walk leads there.)
    Objective { optional: true, needs: Some(&RUBBLE_PAST), ..plain("come to the Adamantine Forge's hall", "WLD_Main_A", Goal::Reach(FORGE, 14.0), Done::Flag(SAW_FORGE)) },
    // The two mithral veins of Grymforge (the audit of 2026-12-18; 10 hit points each, on the stage): broken, each leaves a mithral ore,
    // which the forge melts, one ore for each thing forged. The ore is kept in the pack (`pack::WANTED_LATER`, "Mithral") for the day the
    // forge's use is played; breaking them puts nothing in danger. Once the hall is seen: by then the party stands in Grymforge's galleries.
    Objective { optional: true, needs: Some(&Done::Flag(SAW_FORGE)), ..plain("break the first mithral vein of Grymforge", "WLD_Main_A", Goal::Attack(VEINS[0]), Done::Destroyed(VEINS[0])) },
    Objective { optional: true, needs: Some(&Done::Flag(SAW_FORGE)), ..plain("break the second mithral vein of Grymforge", "WLD_Main_A", Goal::Attack(VEINS[1]), Done::Destroyed(VEINS[1])) },
];
