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
//! What is left out, and why: the masterwork weapon (Act1_FOR_IncompleteMasterwork.txt) is made by combining items in the pack and at the blacksmith's furnace, which the bridge has no action
//! for.

use super::super::super::branches::forge::{ANCIENT_FORGE, BY_IT, MACE_MOULD, MOULD, ORE, ORE_KIND, VEINS};
use super::super::*;
use super::underdark::GLUT_FOLLOWS;
use crate::play::story::gear::forge::GRYM;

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
const BOOTS: &str = "S_UND_MyconidCircle_BootsOfSpeed_fca76ec8-f3dd-446c-bd69-dc2f6ccca285";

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
/// Set once Thrinn was given her boots back.
const BOOTS_GIVEN: &str = "UND_DuergarGuardSergeant_GaveBoots_8dd74496-7a8c-fff8-5b26-f68b06991bf4";

/// The way past the rubble is open: it is destroyed, or the party has been through to the forge.
const RUBBLE_PAST: Done = Done::Either(&Done::Flag(RUBBLE_DESTROYED), &Done::Flag(SAW_FORGE));
/// The rothe are won over to work at the rubble (set in their talk; either flag shows it).
const ROTHE_WON: Done = Done::Either(&Done::Flag(ROTHE_AT_RUBBLE), &Done::Flag(ROTHE_AT_RUBBLE_STATE));
/// The talk with the herdmaster is no more to be had or no more needed: he told of the rubble, the way is open, or he is dead.
const HERDMASTER_HEARD: Done = Done::Either(&RUBBLE_PAST, &Done::Either(&Done::Flag(LEARNED_PROBLEM), &Done::Dead(SKARJALL)));
/// The rothe are won over, or the rubble is past (a talk lost to the rothe's roll is taken back by `undo`, not counted done).
const ROTHE_SETTLED: Done = Done::Either(&RUBBLE_PAST, &ROTHE_WON);
/// Thrinn has her boots or is dead (the party's fight at the cave-in kills her where it is fought on the side of the gnomes).
const BOOTS_SEEN_TO: Done = Done::Either(&Done::Flag(BOOTS_GIVEN), &Done::Dead(THRINN));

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
/// Thrinn is told where the boots were found, and takes them.
const THRINN_ANSWERS: (&[&str], &[&str]) = (&["your boots", "found your", "brought your", "boots"], &["attack", "kill", "keep them", "keep the boots", "steal"]);

/// Sergeant Thrinn's boots handed back (before the cave-in's fight, in which she falls).
pub(crate) const BOOTS_LINE: &[Objective] = &[
    // Find the Missing Boots (Act1_UND_LoneDuergar.txt: `UND_DuergarGuardSergeant_GaveBoots` is set in Thrinn's talk, the reward is her choice of the
    // Bracing Band or the Kushigo armour, bg3.wiki). Done only while the party still carries the boots the myconids' injured gnome gave (`needs`).
    // (Thrinn stands with Nere's guards and falls in the fight at the cave-in once the party has taken the gnomes' side: this line therefore
    // stands before the elder Brithvar's offer, see `act1::after`.)
    Objective {
        optional: true,
        needs: Some(&Done::Held(BOOTS)),
        prefer: THRINN_ANSWERS.0,
        avoid: THRINN_ANSWERS.1,
        ..plain("give the missing boots back to Sergeant Thrinn", "WLD_Main_A", Goal::Talk(THRINN), BOOTS_SEEN_TO)
    },
];

/// The journey by the map to the forge's own waypoint, once one of the party has stepped over the lava to it.
pub(crate) const ACROSS: &str = "join whoever crossed to the Ancient Forge by the map";

/// The casting that calls Grym, and the fight with him.
pub(crate) const CASTS: &str = "cast the mace at the Adamantine Forge and beat Grym";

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
    Objective { optional: true, rested: true, needs: Some(&Done::Both(&MOULD, &ORE)), ..plain(CASTS, "WLD_Main_A", Goal::Forge, GRYM_DEAD) },
    // (The hammer that felled him struck the ore as well: the journal pays 120 for taking the mace.)
    Objective { optional: true, needs: Some(&GRYM_DEAD), ..plain("take the mace cast at the Adamantine Forge", "WLD_Main_A", Goal::Forge, Done::Step("UND_AdamantineForge", "ItemPickedUp")) },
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
