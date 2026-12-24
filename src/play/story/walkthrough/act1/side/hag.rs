//! The first act's side quests of the hag Ethel, Mayrina and the lair behind the teahouse's fireplace (Act1_HAG_*.txt).
//!
//! Two parts, told apart on purpose. The first is a visit: the party sees through the fireplace's illusion, goes down by the portal behind it,
//! stands in the lair's first room (which is what the area gate asks of HAG_HagLair) and comes back up. Nothing in it is a fight. The second
//! is the lair's one fight, taken up only by a party of level 5: the gnarled door talked open, Auntie Ethel faced with her thralls and
//! Mayrina's cage looked after, and her plea for mercy answered the way that frees Mayrina and spares Ethel.
//!
//! What the game's scripts leave no way round (the probes' goal scripts are the ground truth): the only scene in which Ethel lives and Mayrina
//! is freed is the plea she makes inside the fight (Act1_HAG_HagLair_Combat.txt:729-757), when her health is under a fifth at the start of her
//! turn. Mayrina was moved into the lair's cage when the teahouse's first scene ended on "Leave" (Act1_HAG_Hag.txt:497-500 and Act1_HAG_HagLair_Combat.txt:470-500), so no
//! talk upstairs brings Ethel to drop her disguise any more.
//!
//! After the fight come the lair's own camp (the granite cave's, for the area gate), the wand of Mayrina's husband from the workshop and her talk at his
//! grave behind the teahouse (`GRAVE_TALK`): the wand given her with good wishes, which the journal closes as "LeftHusband".

use super::super::*;

/// Auntie Ethel (Act1_HAG_Hag.txt:5): a trader at the teahouse until she drops her disguise, the lair's mistress after.
const ETHEL: &str = "S_HAG_Hag_c457d064-83fb-4ec6-b74d-1f30dfafd12d";
/// Mayrina, the pregnant woman Ethel keeps (Act1_HAG_HagLair_Combat.txt:131): in the lair's cage once the teahouse scene is over.
const MAYRINA: &str = "S_HAG_Hagspawn_SurrogateMother_08c970d7-3138-45e8-8965-68eadf4b07cd";
/// The fire the teahouse's fireplace seems to burn: an illusion of Ethel's over the way down (Act1_HAG_ForestIllusion.txt:916). The box around
/// it (`S_HAG_FireplaceIllusion_Box_1881d262-e0dc-44bf-b8a0-cabc5cc300ee`, Act1_HAG_ForestIllusion.txt:39) makes each who comes into it roll
/// Investigation against 10 to see through it; the item is what the party walks to, being in the middle of that box.
const FIREPLACE_ILLUSION: &str = "S_HAG_HagLairAccess_FireIllusion_66b0ba70-059e-47ec-81c7-8434ab263f79";
/// How near to the illusion all the party stands, for each to have rolled (the box is some metres across).
const LOOKING: f64 = 5.0;
/// Set once somebody saw through the fireplace's illusion (Act1_HAG_ForestIllusion.txt:39 and 913-918): its way is opened then.
const NOTICED: &str = "HAG_HagSpawn_State_NoticedFireplaceIllusion_0e70ddd2-4f79-4c31-9709-6631d505b42d";
/// Set when Ethel's illusions drop (she fled by the fireplace, or died): the way is open for good (Act1_HAG_Hag.txt:348-355).
const ILLUSION_DROPPED: &str = "HAG_LairEntranceEvent_Event_DropIllusion_a5ec3b10-5876-4a19-8cc6-59fd8dc31982";
/// Set once Ethel is dead, given mercy or knocked out in the lair (Act1_HAG_HagLair_Combat.txt:22-26, 848-854).
const HAG_DEFEATED: &str = "HAG_Hag_State_HagDefeated_7a1acad0-589f-ae02-f712-f0d24080d720";
/// The way down is known: the illusion was seen through or has dropped, or Ethel is beaten. (Not the proxy door's being open: a door that
/// leads elsewhere counts as open the bot's way before it is, and the looking at the fire would be skipped.)
const WAY_DOWN_KNOWN: Done = Done::Either(&Done::Flag(NOTICED), &Done::Either(&Done::Flag(ILLUSION_DROPPED), &Done::Flag(HAG_DEFEATED)));
/// The portal behind the fireplace, used like a door: Ethel herself flees by it (Act1_HAG_Hag.txt:394-399), and it sets its user down at
/// the lair's top (`S_HAG_HagLair_ToTeaHouse_96663c68-8d9b-4793-ad30-89fd08efd77a`, at about (-285, 570)).
const LAIR_PORTAL: &str = "S_HAG_HagLair_PortalToLair_b9e148b4-7b9b-45e5-bef4-f0673fffc93e";
/// The portal in the lair that leads back up to the teahouse (the probes' object list of the wild country, WLD_Main_A.txt:6524).
const LAIR_UP: &str = "S_HAG_HagLair_PortalToTeaHouse_9f66fbab-b85e-4246-8078-a3989513582f";
/// How near the lair's way up the party is anywhere in the lair (its box is some 230 m by 140 m, and the way up at its top).
const IN_LAIR: f64 = 250.0;
/// How far from the lair's way up the party is once it is back in the teahouse (the two lie some 380 m apart; the lair's far end is 205 m
/// from its way up).
const OUT_OF_LAIR: f64 = 300.0;
/// The area table's name of the lair (Overgrown Tunnel): stood in, the area gate has what it asks of it.
const LAIR_AREA: &str = "HAG_HagLair";
/// The party is in the lair and strong enough for its fight (the wiki: the fight is "workable at level 4 if the clones are hit first, with a
/// wipe reported"; at level 5 with all four of the party it is the level the hag herself is).
const READY_FOR_ETHEL: Done = Done::Both(&Done::PartyLevel(5), &Done::Near(LAIR_UP, IN_LAIR));
/// The gnarled door of the lair, an illusion of the hag's with a prisoner's mind in it (Act1_HAG_HagLair_TalkingDoor.txt:4, 32-44). A locked
/// door: using it starts its talk (lines 66-74).
const TALKING_DOOR: &str = "S_HAG_HagLair_TalkingDoor_54c9fbfc-53d6-4509-a002-c1070c441611";
/// The floor at the gnarled door's foot (`S_HAG_HagLair_TalkingDoorDialogTrigger`, about (-306.6, 16.7, 584.4)): the door's own spot hangs in its wall.
const DOOR_FOOT: &str = "S_HAG_HagLair_TalkingDoorDialogTrigger_7579adb8-6255-4a5c-b142-53b2cb8cf59d";
/// Set on each who walks past the door (Act1_HAG_HagLair_TalkingDoor.txt:126-137).
const PASSED_DOOR: &str = "HAG_HagLair_State_PlayerPassedDoor_6cbcd1d7-c5ef-4587-aaf6-2b0a56adc30b";
/// The door's talk, from its own scripts and dialog (HAG_HagLair_TalkingDoor.lsj): the party says it has come for the hag; a failed Arcana
/// roll (DC 15) leaves "If I kill the hag, you'll be free." (Persuasion DC 10); a passed one lets the party see through the door and walk in.
/// And the Intimidation roll last: passed, it sets what the others set (93e71642 → 6f6e2e32, `36b8f164`), and once the door was talked to,
/// its greeting (05e415c7) offers nothing else but leaving. (Avoided, the door was left seven times over in a minute, 2026-12-18.) Never
/// "Not happening. The hag will die first" (the door stays shut).
const DOOR_TALK: (&[&str], &[&str]) = (
    &["no time to chat", "i mean it", "if i kill the hag", "i can see through you", "burn you to ashes", "i will kill here today"],
    &["roar", "least of your problems", "not happening", "are you going to open up", "leave."],
);
/// The four masked victims, thralls of Ethel that attack on sight and are meant to be spared (Act1_Tutorials_Act1Only.txt:19-22 marks them for
/// the non-lethal tutorial). Only Regret regains her mind, but none of them is struck dead.
const THRALLS: &str = "S_HAG_Hag_MaskedVictim";
/// Set when the bargain "keep the girl, I'll take the power" (or the drow's) is struck: Mayrina is taken away (Act1_HAG_HagAmbush.txt:53).
const MOTHER_TAKEN: &str = "HAG_Hag_State_HagTookMother_38dc6752-5ab3-e108-64ed-fe63971d69fd";
/// Set once Ethel is dead: the journal's "HagDead" (Act1_HAG_HagAmbush.txt:52 and Act1_HAG_Hag.txt:9). She is spared, so the save is loaded.
const ETHEL_DEAD: &str = "HAG_Hag_State_IsDead_781391e2-7d33-642d-28c0-e9b06cde32bb";
/// Set when the party has seen Mayrina dead (Act1_HAG_HagAmbush.txt:198), by a bomb on her cage or a blow of the party's own.
const MAYRINA_DEAD: &str = "HAG_Hagspawn_Knows_SurrogateMotherDead_84db6af7-3f52-4ae9-a3fc-7ce5a35fc16c";
/// What turns the fight into a loss beyond mending: Ethel dead, Mayrina given up, Mayrina dead (the save before is loaded, as a player would).
const FIGHT_LOST: [&str; 3] = [ETHEL_DEAD, MOTHER_TAKEN, MAYRINA_DEAD];
/// Ethel's plea (HAG_HagLair_HagBegsForMercy.lsj, with the game's own wording): she is asked for Mayrina, alive and free. A Barbarian (Karlach)
/// is shown the skull line (Intimidation DC 15), the others the Intimidation DC 20 and the Deception DC 20 lines; each success sets
/// `HagGaveReward` (an ability point; Mayrina free and Ethel gone), each failure comes back to a menu that still has "Let Mayrina go". Never
/// "Keep the girl. I'll take the power", the dead hag, or the pact without Mayrina.
const MERCY_TALK: (&[&str], &[&str]) = (
    &["what i want is mayrina", "turn your skull", "reinforcements are nearly here", "hand over mayrina", "let mayrina go"],
    &["keep the girl", "take the power", "dead hag", "bathe in your blood", "give me power", "keep your life", "head on a pike", "no bargain", "go on"],
);
/// Mayrina's lever: it moves her cage to the pen's door (Act1_HAG_HagLair_Combat.txt:16, 502, 551-590). Whoever frees her this way after a
/// fight the plea did not end has her in the open.
const PEN_LEVER: &str = "S_HAG_HagLair_PenDoorLever_1e48ac14-7c05-4618-9c80-712d9173e41b";
/// Set once the pen's door has been opened (Act1_HAG_HagLair_Combat.txt:564-566).
const PEN_OPENED: &str = "HAG_HagLair_PenOpened_caa8579f-036d-4884-87df-89ef6fd6b91b";
/// The quest of the journal ("Save Mayrina"), by the id of the story's scripts (Act1_HAG_HagSpawn.txt:22).
const SAVE_MAYRINA: &str = "HAG_HagSpawn";
/// Mayrina is out of the cage already: the plea freed her, or the pen was opened.
const MAYRINA_FREE: Done = Done::Either(&Done::Flag(PEN_OPENED), &Done::Either(&Done::Step(SAVE_MAYRINA, "MercyMayrinaFree"), &Done::Step(SAVE_MAYRINA, "MayrinaAndReward")));
/// Mayrina's talk once she is out of the cage (HAG_Hagspawn_SurrogateMother_Lair.lsj): she is asked how she fares, and the locket she offers is
/// left with her. Its end sets the journal's "SavedMayrina". Never the unkind lines.
const MAYRINA_TALK: (&[&str], &[&str]) = (
    &["yes. she's left this place for good", "i took care of her", "why the hells would you even consider that", "keep it. you don't owe me anything"],
    &["less crying", "whining", "shouldn't have helped", "pure selfishness", "worthless"],
);
/// The wand of Mayrina's husband ("Bitter Divorce"), a story item of the lair's workshop (Act1_HAG_HagSpawn.txt:9, 467; the wiki's "Save Mayrina"): held
/// by the party it sets the journal's "FoundWand" (Act1_HAG_HagAmbush.txt:217-235) and gives Mayrina's talk at the grave its offer.
const WAND: &str = "S_HAG_Wand_SummonHusband_70bc9907-91c1-4e69-ad50-53e402eca22f";
/// How Mayrina's talk at her husband's grave ends, by the journal's steps (HAG_Hagspawn_ResurrectHusband.lsj): she and Connor leave for Baldur's Gate
/// (`LeftHusband`, 60 experience at level 4, and the approval of Wyll, Gale and Karlach), or the wand was kept, broken or the husband struck down.
const HUSBAND_ENDED: Done = Done::Either(
    &Done::Step(SAVE_MAYRINA, "LeftHusband"),
    &Done::Either(&Done::Step(SAVE_MAYRINA, "TookHusband"), &Done::Either(&Done::Step(SAVE_MAYRINA, "DestroyedWand"), &Done::Step(SAVE_MAYRINA, "KilledHusband"))),
);
/// Mayrina's talk at the grave (HAG_Hagspawn_ResurrectHusband.lsj): she is told of the wand, it is pointed at the coffin, and the wand is given her with
/// good wishes. Never "Snap the wand in two." (no experience, she curses the party), "Pocket the wand anyway." and "I'll make use of him" (the wand
/// kept, the wife robbed), nor the blows at her husband, nor the burying of him again.
pub(crate) const GRAVE_TALK: (&[&str], &[&str]) = (
    &["i found a wand", "point the wand", "good luck to you and connor", "all yours", "this is how things turned out"],
    &["snap the wand", "pocket the wand", "make use of him", "kill the undead", "smite", "get in my way", "bury him again", "dead should stay dead"],
);

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The way down (Act1_HAG_ForestIllusion.txt:39, 911-918): each of the party who comes into the box about the fire rolls Investigation against
    // 10, once; one success sets NOTICED and opens the door-proxy of the way. (The ring of mushrooms in the backyard is off the stage until a lair
    // ring was used, and the Underdark's likewise.) Done by all four standing there: the rolls are theirs, and are not made again.
    Objective {
        optional: true,
        ..plain("look at the teahouse's fireplace", "WLD_Main_A", Goal::Reach(FIREPLACE_ILLUSION, 3.0), Done::Either(&WAY_DOWN_KNOWN, &Done::AllNear(FIREPLACE_ILLUSION, LOOKING)))
    },
    // Down behind the fireplace by its portal, the party gathered, as the hag herself goes. With Ethel in her house the walk through is a
    // trespass in her eyes (Act1_HAG_ForestIllusion.txt:918, _CRIME_CrimeTriggers.txt:2273-2330): her warning is answered with "Try to convince them
    // you belong here" (Deception, Persuasion or Intimidation; a success is free passage, a failure sends the party out of the zone, no more).
    // Entering the first room of the lair (Act1_HAG_HagLair_Entrance.txt) sends Ethel to her lair, which is not a fight: a double of hers speaks
    // and goes. The journal's "EnteredLair" (a progress booster: 20 experience at level 4, 30 at level 5) comes with it (Act1_HAG_Hag.txt:425-431).
    Objective {
        optional: true,
        prefer: &["belong here"],
        avoid: &["on my way", "attack", "buy your way"],
        needs: Some(&WAY_DOWN_KNOWN),
        ..plain("go down behind the teahouse's fireplace", "WLD_Main_A", Goal::Use(LAIR_PORTAL), Done::Either(&Done::SetFoot(LAIR_AREA), &Done::Near(LAIR_UP, IN_LAIR)))
    },
    // Back up again (the first room is all that the visit is for, and no camp is to be had from the lair while Ethel lives and is there: the
    // wiki). A party of level 5 stays: the fight below is gone about at once, and what that takes is not walked out of and into again.
    // (`once`: the lair lies under the wild country's own map, less than 300 m from the ground before the goblins' temple. The party went to and fro
    // there between this step and the next, every three seconds, 2026-12-22.)
    Objective {
        optional: true,
        passage: true,
        once: true,
        // (Not by a party that never was down there: the lair lies under the wild country, 205 m from the barn at Waukeen's Rest on the map, and the step sent the party off from there to a
        // portal inside it, 654 m by the walk, 2026-12-25.)
        needs: Some(&Done::SetFoot(LAIR_AREA)),
        ..plain("come back up from the hag's lair", "WLD_Main_A", Goal::Use(LAIR_UP), Done::Either(&Done::Far(LAIR_UP, OUT_OF_LAIR), &Done::PartyLevel(5)))
    },
    // The second part: the fight, for a party of level 5. Down again (rested before, if worn: nothing of the lair allows a camp), unless the party
    // came at level 5 and never left.
    Objective {
        optional: true,
        rested: true,
        prefer: &["belong here"],
        avoid: &["on my way", "attack", "buy your way"],
        needs: Some(&Done::Both(&WAY_DOWN_KNOWN, &Done::PartyLevel(5))),
        ..plain(
            "go back down behind the fireplace for the hag",
            "WLD_Main_A",
            Goal::Use(LAIR_PORTAL),
            Done::Either(&Done::Near(LAIR_UP, IN_LAIR), &Done::Either(&Done::Flag(HAG_DEFEATED), &Done::GivenUp("face Auntie Ethel in her lair"))),
        )
    },
    // The floor at the door's foot first: the door's own spot hangs in its wall, farther from the ground than a use reaches.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&READY_FOR_ETHEL),
        ..plain(
            "walk up to the hag's gnarled door",
            "WLD_Main_A",
            Goal::Reach(DOOR_FOOT, 2.0),
            // (Also done once the door's talk or the fight was given up: the walk to the portal out of the lair led away from the door's foot, and the party
            // was sent back to it, to and fro every ten seconds, 2026-12-19.)
            Done::Either(
                &Done::Near(DOOR_FOOT, 3.0),
                &Done::Either(
                    &Done::Flag(PASSED_DOOR),
                    &Done::Either(&Done::Flag(HAG_DEFEATED), &Done::Either(&Done::GivenUp("threaten the hag's gnarled door open"), &Done::GivenUp("face Auntie Ethel in her lair"))),
                ),
            ),
        )
    },
    // The gnarled door (Act1_HAG_HagLair_TalkingDoor.txt): the party says it will kill the hag; the door's helper portal stands open while the
    // door sees nothing to fear, and the flag of passing is set on those who go by it. A failed roll leaves it shut: the objective is given up
    // in minutes, as an optional one is, and the fight is not gone to. (Named anew on 2026-12-18: the old name, "talk the hag's gnarled
    // door open", was laid aside as fruitless for good after the door was left four times over at 22:35 with "Leave." picked against its
    // threat, which DOOR_TALK now asks for; the threat's roll is the host's, guided.)
    Objective {
        optional: true,
        sleepless: true,
        guided: true,
        prefer: DOOR_TALK.0,
        avoid: DOOR_TALK.1,
        needs: Some(&READY_FOR_ETHEL),
        ..plain("threaten the hag's gnarled door open", "WLD_Main_A", Goal::Use(TALKING_DOOR), Done::Either(&Done::Flag(PASSED_DOOR), &Done::Flag(HAG_DEFEATED)))
    },
    // Ethel at her workshop (Act1_HAG_HagLair_Combat.txt:100-300): level 5, AC 17, about 78 health on Explorer, and doubles that burst at any harm,
    // her four masked thralls (knocked out, never killed) and a bomb at Mayrina's cage on her first turn (the wiki: a fire that burns it, put
    // out by water; the scripts kill her if the cage is destroyed with her in it: Combat.txt:128-157). Her plea comes at the start of her turn once
    // her health is under a fifth (Combat.txt:729-757), and is answered by MERCY_TALK. Every blow of the party's at her is a non-lethal one: she
    // is not to die, and knocked out she would be beaten with no scene (Combat.txt:854), which is the lesser end. Whoever is lost (Ethel dead,
    // Mayrina dead or given away) is taken back to the save before.
    Objective {
        optional: true,
        sleepless: true,
        prefer: MERCY_TALK.0,
        avoid: MERCY_TALK.1,
        focus: &[ETHEL],
        knock_out: &[ETHEL, THRALLS],
        guard: &[MAYRINA],
        undo: &FIGHT_LOST,
        needs: Some(&READY_FOR_ETHEL),
        ..plain("face Auntie Ethel in her lair", "WLD_Main_A", Goal::Reach(ETHEL, 10.0), Done::Flag(HAG_DEFEATED))
    },
    // After a fight the plea did not end (Ethel knocked out, Mayrina still in the cage): the lever opens the pen (Combat.txt:551-590).
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&Done::Flag(HAG_DEFEATED), &Done::Near(LAIR_UP, IN_LAIR))),
        ..plain("pull the lever of Mayrina's pen", "WLD_Main_A", Goal::Use(PEN_LEVER), MAYRINA_FREE)
    },
    // Mayrina out of the cage: her talk (HAG_Hagspawn_SurrogateMother_Lair.lsj) ends with the journal's "SavedMayrina" (a progress step: 20
    // experience at level 4, 30 at level 5; Act1_HAG_HagSpawn.txt:22). She goes to her husband's grave by the teahouse after.
    Objective {
        optional: true,
        sleepless: true,
        prefer: MAYRINA_TALK.0,
        avoid: MAYRINA_TALK.1,
        needs: Some(&Done::Both(&Done::Flag(HAG_DEFEATED), &MAYRINA_FREE)),
        ..plain("hear Mayrina out in the lair", "WLD_Main_A", Goal::Talk(MAYRINA), Done::Step(SAVE_MAYRINA, "SavedMayrina"))
    },
    // The lair is a campsite of the game's own once the hag is gone (the granite cave's, `CAMP_GraniteCave`: the triggers of her combat arena, gallery and workshop
    // are the granite camp's, Act1a_Camp.txt `DB_MiniCampTrigger`; the wiki: no camp there while Ethel lives and is in it). The party goes to camp from the pen's lever,
    // in her combat arena, and returns: the area's visit the area gate asks (the Whispering Depths' waypoint never found, its own camp was given up).
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&Done::Flag(HAG_DEFEATED), &Done::Step(SAVE_MAYRINA, "SavedMayrina"))),
        ..plain("camp in the hag's lair", "WLD_Main_A", Goal::Camp(PEN_LEVER), Done::SetFoot("CAMP_GraniteCave"))
    },
    // Her husband's wand lies in the lair's workshop (the wiki: "found in the Workshop"): taking it sets the journal's "FoundWand", and she has asked
    // for her husband back. Taken before the way up, the party being in the lair still.
    Objective {
        optional: true,
        sleepless: true,
        needs: Some(&Done::Both(&Done::Flag(HAG_DEFEATED), &Done::Step(SAVE_MAYRINA, "SavedMayrina"))),
        ..plain("take the wand of Mayrina's husband from the hag's workshop", "WLD_Main_A", Goal::Take(WAND), Done::Either(&Done::Held(WAND), &HUSBAND_ENDED))
    },
    // Up out of the lair for good, the party gathered by the portal.
    // (Only for a party of level 5, which goes down for the fight, and `once`: as the way up above.)
    Objective {
        optional: true,
        passage: true,
        once: true,
        needs: Some(&Done::PartyLevel(5)),
        ..plain("leave the hag's lair for the teahouse", "WLD_Main_A", Goal::Use(LAIR_UP), Done::Far(LAIR_UP, OUT_OF_LAIR))
    },
    // At her husband's grave behind the teahouse (the wiki: X -69, Y 224) Mayrina waits with his coffin (Act1_HAG_HagSpawn.txt:189-272): spoken to with
    // the wand in the pack, her talk offers its use, and "Here's the wand. Good luck to you and Connor." sends the two to Baldur's Gate for a cure, the
    // journal's "LeftHusband" (60 experience at level 4). The wand is not pointed at anybody else, and no blow is struck.
    Objective {
        optional: true,
        prefer: GRAVE_TALK.0,
        avoid: GRAVE_TALK.1,
        needs: Some(&Done::Both(&Done::Held(WAND), &Done::Step(SAVE_MAYRINA, "SavedMayrina"))),
        ..plain("give Mayrina the wand at her husband's grave", "WLD_Main_A", Goal::Talk(MAYRINA), HUSBAND_ENDED)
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
    fn the_door_is_threatened_not_left() {
        // (The options of 2026-12-18 22:35, live: "Leave." was picked four times over.)
        let door = offered(&["[INTIMIDATION] Open up, or I'll burn you to ashes.", "Leave."]);
        assert_eq!(choose(&door, DOOR_TALK.0, DOOR_TALK.1), Some(0));
    }

    #[test]
    fn ethel_is_asked_for_mayrina() {
        // (HAG_HagLair_HagBegsForMercy, after the bargain is offered: the game's own wording.)
        let plea = offered(&["No good can come of this. Let Mayrina go.", "Keep the girl. I'll take the power.", "I think a dead hag is the answer here."]);
        assert_eq!(choose(&plea, MERCY_TALK.0, MERCY_TALK.1), Some(0));
    }
}
