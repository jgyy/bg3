//! Every quest of the first two acts' journal, each with the steps of the journal it ends well by and the steps of the line that bring those about, or with why it is left to end as
//! it may (the user, 2026-12-28: "help edit code such that future playthrough act 1 and 2 all quests are coded and will complete"). The names and the ends are the game's own
//! (`quests.json`: a step whose `UnlockDisable` is 2 closes its quest); which of them a run came to was read off the journals of five runs, the last on 2026-12-28.
//!
//! The gates of [`super::QUESTS`] hold the party for some of these; this one holds nobody: before each act's last step it tells which quests have not ended well, so that a run that
//! misses one says so, and a test keeps every quest tied to steps the line really has.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::{act1, city};
use crate::bridge::BridgeError;
use crate::logging::Logger;
use crate::play::Player;
use crate::{log_info, log_warning};

/// This module's logger.
const LOG: Logger = Logger::new("bg3bot.ledger");
/// The last step of the first act, and that of the second.
const LAST: [&str; 2] = ["step into the pool to the Shadowfell", "take the road to Baldur's Gate"];

/// How a quest comes to its end.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// before the first act's last step, by these steps of the line
    First(&'static [&'static str]),
    /// before the second act's last step, by these
    Second(&'static [&'static str]),
    /// in the third act, whatever was done for it before, by these
    Third(&'static [&'static str]),
    /// not at all, and why
    Left(&'static str),
}

/// A quest of the journal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Page {
    /// its name in the game's files
    quest: &'static str,
    /// the steps of the journal that are a good end of it, any of them
    ends: &'static [&'static str],
    /// how it comes to it
    by: End,
}

/// A page of the ledger.
const fn page(quest: &'static str, ends: &'static [&'static str], by: End) -> Page {
    Page { quest, ends, by }
}

/// The two acts' quests.
const PAGES: &[Page] = &[
    // The Nautiloid and the wild country.
    page("TUT_NautiloidEscape", &["EscapedHell"], End::First(&["use the Nautiloid's transponder"])),
    page("TUT_ShadowheartEscape", &["FreedAndRecruited"], End::First(&["recruit Shadowheart"])),
    page("CHA_Chapel", &["Exit", "JergalAtCamp", "ConnectedSarcophagusJergal"], End::First(&["open Jergal's tomb"])),
    page("CHA_LaezelRecruit", &["Recruited", "InvitedCamp"], End::First(&["break Lae'zel's cage", "recruit Lae'zel"])),
    page("HAG_HagSpawn", &["LeftHusband"], End::First(&["hear Mayrina out in the lair", "give Mayrina the wand at her husband's grave"])),
    page("FOR_UnfortunateGnome", &["GnomeNotToCamp", "GnomeToCamp", "GnomeLeft"], End::First(&["stop the windmill", "free the gnome from the windmill"])),
    page("FOR_IncompleteMasterwork", &["ObtainedGreatsword", "ObtainedDagger", "ObtainedSickle"], End::First(&[act1::masterwork::BARK_TAKEN, act1::masterwork::FORGED])),
    page("PLA_ZhentShipment", &["Rewarded_ZhentReturned", "ChestOpened"], End::First(&["report to Zarys in the Zhentarim's hideout", act1::side::zhent::OPENS_SHIPMENT])),
    page("PLA_StuckHalfElf", &["ReturnedGold"], End::First(&["free Benryn from the beam in the burning inn", "take the dowry ring out of the barn's chest", "give Benryn the dowry ring"])),
    page("PLA_PaladinsOfTyr", &["AndersPermadefeated", "PaladinsPermadefeated"], End::First(&["strike down the false paladins at the tollhouse"])),
    // The grove.
    page("DEN_VoloAdventure", &["VoloCamp"], End::First(&["go to Volo's cage"])),
    page("DEN_CapturedGoblin", &["Saved"], End::First(&["open Sazza's cage", "speak for Sazza before Minthara"])),
    page("DEN_Thieflings", &["DoneOutsmartedKids", "BefriendedTieflings"], End::First(&[act1::kids::TRICK_SEEN])),
    page("DEN_RobbedAdventurer", &["ReturnedLocketFree", "ReturnedLocketReward"], End::First(&[act1::kids::STASH_EMPTIED, "give the locket back to Barth"])),
    page("DEN_HarpyMeal", &["DoneStateChanged", "MetMol"], End::First(&["kill the harpies of the cove"])),
    page("DEN_SnakeCourt", &["ParentThankful"], End::First(&["free the tiefling child the druids hold"])),
    page("DEN_Conflict", &["LeftSafe"], End::First(&["take Zevlor's reward for the goblin hunt"])),
    page("DEN_Conflict_SUB_Goblin", &["LearnedLeaving"], End::First(&["take Zevlor's reward for the goblin hunt"])),
    page("DEN_Conflict_SUB_AoD", &["CelebrationTieflings"], End::First(&["take Zevlor's reward for the goblin hunt"])),
    page("DEN_Conflict_SUB_Ritual", &["FightEndedGood", "Ritual_GobHuntDone"], End::First(&["denounce Kagha before the druids"])),
    page("DEN_Conflict_SUB_Murder", &["KaghaTurnedGood", "Murder_GobHuntDone", "ZevlorRewarded"], End::First(&["denounce Kagha before the druids"])),
    page("DEN_Conflict_SUB_Halsin", &["RathRewarded", "RathRewardedAlt", "Celebration_MetHalsin"], End::First(&["free the druid Halsin"])),
    page("DEN_FindingDoni", &[], End::Left("Doni is lost only in the siege of the grove, which the party that defends the tieflings never lets come")),
    page("DEN_IdolTheft", &[], End::Left("the story gives no step that opens it any more, and the idol stolen turns the druids on the tieflings")),
    // A cure.
    page("GLO_Tadpole", &["SeenChosenThree"], End::Second(&["go in to where Ketheric stands with the chosen"])),
    page("GLO_Tadpole_SUB_Apprentice", &["ApprenticePersuaded", "CuredApprenticePoison"], End::First(&["swear the healer Nettie's oath"])),
    page("GLO_Tadpole_SUB_Druid", &["GoToMoonrise", "GoToMoonrise_NoIntro", "GoToMoonrise_SkippedGrove"], End::First(&["free the druid Halsin"])),
    page("GLO_Tadpole_SUB_Hag", &["HagHostile", "HagTriedTadpoleHeal", "HagDied"], End::First(&["face Auntie Ethel in her lair"])),
    page("GLO_Tadpole_SUB_Priestess", &["PriestessDied", "RefusedHelpGut"], End::First(&[act1::captive::GUT_ASKED, "strike down the goblins' priestess"])),
    page("GLO_Tadpole_SUB_Society", &["GotTheRing"], End::First(&["ask Omeluum for the Ring of Mind-Shielding"])),
    page("GLO_Tadpole_SUB_Creche", &["UsedPurifier"], End::First(&["sit in the zaith'isk"])),
    // The Underdark and Grymforge.
    page("UND_MyconidCircle", &["GotReward"], End::First(&["tell Sovereign Spaw the duergar are slain"])),
    page("UND_BroodingSovereign", &["RefusedCircle"], End::First(&["refuse Glut his war on Spaw's circle"])),
    page("UND_DuergarPoison", &["GnomeCured"], End::First(&["cure the poisoned gnome on Spaw's platform"])),
    page("UND_LoneDuergar", &["GaveBoots_Reward", "GaveBoots_NoReward"], End::First(&[act1::side::forge::BOOTS_BACK])),
    page("UND_MushroomHunter", &["ReportedToDerryth_BaelenIsAlive"], End::First(&["throw Baelen his pack", "tell Derryth that Baelen is free"])),
    page("UND_MyconidRevenge", &["Rewarded"], End::First(&["bring Nere's head to Sovereign Spaw"])),
    page("UND_AdamantineForge", &["ItemPickedUp"], End::First(&["take the mace cast at the Adamantine Forge"])),
    page("UND_AdamantineForge_SUB_Rubble", &["DestroyedRubble", "PassedRubble"], End::First(&["break the rubble that bars the way to the forge"])),
    page(
        "UND_GnomeRescue",
        &["ThankedFreed_BarcusThulla", "ThankedFreed_Barcus", "ThankedFreed_BeldronThulla", "ThankedFreed_Beldron"],
        End::First(&["stand against Nere for the gnomes", "have the gnomes set free"]),
    ),
    page("UND_CaveIn", &["AttackedNere", "NerePermaDefeated", "FreedNere"], End::First(&["stand against Nere for the gnomes"])),
    page("UND_CaveIn_SUB_Eye", &["KilledEye"], End::First(&[act1::after::PUT_OUT_THE_EYE])),
    page("UND_CaveIn_SUB_Smokepowder", &["Smokepowder_CaveInCleared"], End::First(&["talk the runaway gnome Philomeen out of her runepowder", "break the cave-in over Nere"])),
    page("UND_MonkAmulet", &["AcceptedMadness", "FoughtMadMonk"], End::Third(&[act1::side::forge::TAKES_AMULET, city::rivington::SHIRRAS_TOMB, city::rivington::HEARS_THE_MONK])),
    // The Mountain Pass.
    page("CRE_Hatchery", &["GaveGithyankiEgg", "GaveGithyankiEgg_PaidUpfront"], End::First(&["take the crèche's last egg", "hand Lady Esther the githyanki egg"])),
    page("CRE_BloodOfLathander", &["AvoidedLathanderTrap", "DisarmedLathanderTrap", "EscapedLathanderTrap"], End::First(&["take the Blood of Lathander from its altar"])),
    page("CRE_ReclaimTheNest", &["ReportedBack"], End::First(&["hear the blue jay by the monastery's trail out"])),
    page("ORI_COM_Laezel_SUB_ProceedWithoutCreche", &[], End::Left("it opens only where the crèche is passed by, and the party goes there")),
    // The road to Moonrise, and the cursed lands.
    page("GLO_PathToMoonrise", &["ReachedSCL"], End::Second(&["go down to the Shadow-Cursed Lands"])),
    page("GLO_PathToMoonrise_SUB_MountainPath", &["Mountain_ReachedSCL_MountainPass", "Mountain_ReachedSCL_Grymforge"], End::Second(&["go down to the Shadow-Cursed Lands"])),
    page("GLO_PathToMoonrise_SUB_UnderdarkPath", &["Underdark_ReachedSCL_MountainPass", "Underdark_ReachedSCL_KethericCity"], End::Second(&["go down to the Shadow-Cursed Lands"])),
    page("GLO_Moonrise", &["FacedKethericMT", "HadAudience"], End::Second(&["fight Ketheric on the roof of Moonrise"])),
    // (The convoy stands on the road down from the pass, before any Harper is met: cowed, its drider is out of reach of the ambush, and the quest ends so. That end is had for the pixie's ward an
    // hour sooner, without which nothing else in these lands is gone for.)
    page("GLO_Moonrise_SUB_Caravan", &["DriderUnavailable", "BetrayedDrider"], End::Second(&["talk the drider out of his lantern"])),
    page("GLO_Moonrise_SUB_Shadowcurse", &["ReleasedPixie"], End::Second(&["take the drider's moonlantern and free its pixie"])),
    page("GLO_Moonrise_SUB_MarcusCapture", &["SavedIsobel"], End::Second(&["stand by Isobel at the Last Light Inn"])),
    page("GLO_Moonrise_SUB_Relic", &["Relic_FreedNS"], End::Second(&["see the Nightsong freed"])),
    page("GLO_Moonrise_SUB_ZrellCapture", &[], End::Left("Z'rell asks for Isobel only of those who brought the Nightsong back to Ketheric")),
    page("MOO_EndKetheric", &["FoundKethericNetherstone"], End::Second(&["take Ketheric's Netherstone"])),
    page("MOO_MintharaFate", &["MintharaEscapedToCamp"], End::Second(&["recruit Minthara"])),
    page("MOO_GnomeRescue", &["BarcusReward", "WulbrenRewardHav"], End::Second(&["see the prisoners out of Moonrise's prison", "take Barcus's thanks at the Last Light Inn"])),
    page("HAV_SaveTieflingPrisoners", &["RescueSuccess"], End::Second(&["see the prisoners out of Moonrise's prison"])),
    page("HAV_FindRolan", &["SiblingsReunited"], End::Second(&["save Rolan from the shadows on the battlefield", "hear Rolan's thanks with his brother and sister back"])),
    page("COL_FindZevlor", &["ZevlorSaved"], End::Second(&["release the colony's pods for Zevlor", "talk to Zevlor after the pod fight"])),
    page("SCL_LiftingTheCurse", &["CurseLifted"], End::Second(&["hold Halsin's portal against the shadows", "let Oliver give Thaniel his strength back"])),
    page("SCL_CursedFist", &["BringHalsin", "HalsinThereWhenWoken"], End::Second(&["wake Art Cullagh with his lute", "bring Halsin to Art Cullagh"])),
    page("SCL_Inquisition", &["FoundMasonResistance"], End::Second(&["read the masons' log in their hidden cellar"])),
    page("SCL_ServantOfTheRaven", &["TaskCompleted"], End::Second(&["hand He Who Was the ledger and judge Madeline"])),
    page("TWN_FindArabellasParents", &["ArabellaTalkedJergal"], End::Second(&["find Arabella's parents in the House of Healing", "tell Arabella in camp her parents are dead"])),
    page("SHA_OldEnemy", &["BrokeContract", "DefeatedOrphon"], End::Second(&["kill the last justiciar", "tell the orthon the last justiciar is dead"])),
    page("SHA_OldEnemy_SUB_BreakContract", &["LiftedContract", "ReturnToOrthon"], End::Second(&["tell the orthon the last justiciar is dead"])),
    // The companions.
    page("ORI_COM_ShadowHeart_SUB_Justiciar", &["Nightsong_Spared"], End::Second(&["see the Nightsong freed"])),
    page("ORI_COM_Gale_MagicCircle", &["Destroyed", "Crafted"], End::Second(&["erase the sigils of Balthazar's ritual circle with Gale"])),
    page(
        "ORI_COM_Karlach_SUB_ForgingOfTheHeart",
        &["KarlachFullyUpgraded_Act2", "KarlachFullyUpgraded_Act3"],
        End::Second(&["have Dammon mend Karlach's engine in the grove", "have Dammon finish Karlach's engine at Last Light"]),
    ),
    page("ORI_COM_Gale_Letter", &[], End::Left("it opens only with Gale dead")),
    // What the third act ends.
    page("FOR_DangerousBook", &["FinishedTome"], End::Third(&["read the Necromancy of Thay to its last page", "read the Tharchiate Codex", "read the Necromancy of Thay's last secret"])),
    page("SHA_Nightsong", &["LorroakanDead", "NightsongDefeated_WizardsDefeated"], End::Third(&["see the Nightsong freed", "tell Dame Aylin of Lorroakan"])),
    page("ORI_COM_ShadowHeart_SUB_OldFriend", &["EnemyOfShar_MetNocturne"], End::Third(&["bring Shadowheart to her old friend in the cloister"])),
];

/// The names a quest is asked by: its own, and the one it bears where its companion is the hero.
fn names(quest: &str) -> [String; 2] {
    let hero = match quest {
        "ORI_COM_ShadowHeart_SUB_Justiciar" => "ORI_Avatar_ShadowHeart_SUB_ChosenOfShar".to_string(),
        _ => quest.replace("ORI_COM_", "ORI_Avatar_"),
    };
    [quest.to_string(), hero]
}

/// Before `step`, an act's last: tells once in each run of the bot which of the quests that were to have ended by then have not ended well (`told`: the acts told of already).
pub(crate) fn tell(player: &Player, host: &str, step: &str, told: &mut BTreeSet<&'static str>) -> Result<(), BridgeError> {
    let Some((act, last)) = LAST.into_iter().enumerate().find(|(_, last)| *last == step) else { return Ok(()) };
    if told.contains(last) {
        return Ok(());
    }
    let due: Vec<&Page> = PAGES.iter().filter(|page| matches!((page.by, act), (End::First(_), _) | (End::Second(_), 1))).collect();
    let asks: Vec<(usize, Value)> = due
        .iter()
        .enumerate()
        .flat_map(|(k, page)| {
            let ask = move |quest: String| page.ends.iter().map(move |end| (k, json!({ "query": "QuestUpdateIsUnlocked", "args": [host, quest, end, null] })));
            names(page.quest).into_iter().flat_map(ask)
        })
        .collect();
    let answers = player.bridge.batch(&asks.iter().map(|(_, ask)| ask.clone()).collect::<Vec<_>>())?;
    let ended: BTreeSet<usize> = asks.iter().zip(&answers).filter(|(_, answer)| answer.pointer("/args/3").and_then(Value::as_i64) == Some(1)).map(|((k, _), _)| *k).collect();
    log_info!(LOG, "before the step \"{last}\": {} of the {} quests due by now have ended well", ended.len(), due.len());
    for (_, page) in due.iter().enumerate().filter(|(k, _)| !ended.contains(k)) {
        let steps = match page.by {
            End::First(steps) | End::Second(steps) | End::Third(steps) => steps.join("\", \""),
            End::Left(why) => why.to_string(),
        };
        log_warning!(LOG, "the quest {} has not ended well (by \"{steps}\")", page.quest);
    }
    told.insert(last);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::MAIN_LINE;
    use super::*;

    #[test]
    fn every_quest_of_the_first_two_acts_is_brought_about_by_steps_the_line_has() {
        let line = |name: &str| MAIN_LINE.iter().position(|o| o.name == name);
        let lasts = LAST.map(|last| line(last).expect("the acts' last steps are of the line"));
        let mut missing = Vec::new();
        for page in PAGES {
            let (steps, by) = match page.by {
                End::First(steps) => (steps, lasts[0]),
                End::Second(steps) => (steps, lasts[1]),
                End::Third(steps) => (steps, MAIN_LINE.len()),
                End::Left(why) => {
                    assert!(page.ends.is_empty() && why.len() > 20, "{}: left with a reason", page.quest);
                    continue;
                }
            };
            assert!(!page.ends.is_empty() && !steps.is_empty(), "{}: an end, and what brings it", page.quest);
            for step in steps {
                match line(step) {
                    Some(at) if at < by => {}
                    Some(_) => missing.push(format!("{}: \"{step}\" comes after its act", page.quest)),
                    None => missing.push(format!("{}: no step \"{step}\"", page.quest)),
                }
            }
        }
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn no_quest_is_written_down_twice() {
        let ids: BTreeSet<&str> = PAGES.iter().map(|page| page.quest).collect();
        assert_eq!(ids.len(), PAGES.len());
        assert_eq!(names("ORI_COM_Gale_MagicCircle")[1], "ORI_Avatar_Gale_MagicCircle", "the hero's own");
        assert_eq!(names("DEN_Conflict"), ["DEN_Conflict".to_string(), "DEN_Conflict".to_string()]);
    }
}
