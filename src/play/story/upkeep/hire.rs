//! A hireling hired from Withers in camp, once, and sent away again at once: the achievement "Outsourcing" (`BG3_Quest15`, "Recruit a
//! hireling"; the story's `GLO_Achievements_Gustav.txt` unlocks it in `PROC_Hirelings_Hire`, which the hireling screen's choice calls).
//! (The user, 2026-12-21: "keep on coding out all the steam achievements as detailed as possible".)
//!
//! The way is the game's own (`CAMP_Jergal.lsj` and `Hirelings.txt` of the game's data): Withers is asked "I would like to talk about
//! hirelings.", then "Recruit a hireling. (gold)". With the party full he says "Impossible. Thy party is full." and the companion swap's
//! talk (`GLO_CompanionSwap_Hirelings`) asks who makes room: the one the party misses least ([`BENCH`]). His "Choose." ends the talk and
//! opens the hireling screen (`Mods/MainUI/GUI/Pages/Henchmen.xaml`: a list of classes, `presetOrigins`, and its `FinishButton`), where
//! the first class there is to have is taken ([`crate::play::menus`]). The hireling, with the achievement had, is let go the same way
//! ("I would like to talk about hirelings.", "Dismiss a hireling.", "I would like to dismiss ..."): it leaves for Withers' ledger, its
//! things handed to the host, and the companion who made room is asked back as the camp's roster asks anybody along.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{busk, LOG, TALK_AT_MOST, WALK_PACE, WITHERS};
use crate::bridge::BridgeError;
use crate::log_info;
use crate::play::menus::Hiring;
use crate::play::story::travel;
use crate::play::{Player, Step};

/// The achievement, by its English name.
pub(crate) const OUTSOURCING: &str = "Outsourcing";

/// The hirelings, one of each class (`DB_Hirelings_HACK_Classes` of `Hirelings.txt`): who is hired is one of them.
const HIRELINGS: [&str; 12] = [
    "S_GLO_Hirelings_Barbarian_7bed07ee-d1db-498d-bbfd-600ddf04676e",
    "S_GLO_Hirelings_Bard_4d3c9cb3-ca34-46ba-9c81-44081270bfde",
    "S_GLO_Hirelings_Cleric_12e541ac-1eb3-4b8c-a8b8-95263e30b217",
    "S_GLO_Hirelings_Druid_49f522f8-9ac9-431e-ab39-a45e38e222c2",
    "S_GLO_Hirelings_Fighter_d61d12ad-dc80-4805-8c6e-fb876da196cd",
    "S_GLO_Hirelings_Monk_0b149cab-4438-467a-953d-8697535b953d",
    "S_GLO_Hirelings_Paladin_244e782b-a99c-444a-bd8d-d356c26c2902",
    "S_GLO_Hirelings_Ranger_0488a406-402c-4bd1-ba38-63b28c112d8d",
    "S_GLO_Hirelings_Rogue_e4818484-7ee4-466b-82b3-60bbd7b2ff8f",
    "S_GLO_Hirelings_Sorcerer_097aa418-eda5-47f9-867f-29a4339be03e",
    "S_GLO_Hirelings_Warlock_ee3f1f8d-f2d1-43f2-aba0-72cacafce03c",
    "S_GLO_Hirelings_Wizard_2c8c93f0-898b-42d6-b2ca-cf4922852632",
];

/// The story's count of hirelings hired, one flag for each count (`DB_GLO_ExclusiveFlag("Hirelings_Hired_Count", ...)`).
const HIRED: [&str; 3] =
    ["Hirelings_State_Hired_1_23ddc0ed-5859-4a03-a563-d1d284499586", "Hirelings_State_Hired_2_b977620c-7459-4665-a214-405681a7f46b", "Hirelings_State_Hired_3_6551a28f-bd68-42fd-a2b8-68d54022ddb2"];

/// Withers' line that opens his hirelings' talk.
const ABOUT: &str = "i would like to talk about hirelings";
/// The companion swap's lines that have one stay in camp for the hireling, the one the party misses least first (the healer and the
/// Lower City's own last); the avatar's own line ("I can leave Wyll behind.") is never said.
pub(crate) const BENCH: [&str; 9] = [
    "i'll leave lae'zel behind",
    "i'll give gale a break",
    "karlach can stay here",
    "you can swap out with minsc",
    "let jaheira stay behind for now",
    "halsin will stay here",
    "minthara will stay back",
    "i'll replace astarion",
    "have them take shadowheart's place",
];
/// The answers that hire one: Withers' hirelings, his recruiting (it costs gold), then who makes room where the party is full.
pub(crate) const TO_HIRE: &[&str] = &[ABOUT, "recruit a hireling", BENCH[0], BENCH[1], BENCH[2], BENCH[3], BENCH[4], BENCH[5], BENCH[6], BENCH[7], BENCH[8]];
/// The answers that let the hireling go: Withers' hirelings, his dismissing, the one hired.
pub(crate) const TO_DISMISS: &[&str] = &[ABOUT, "dismiss a hireling", "i would like to dismiss"];

/// How much gold the party keeps besides the hireling's price, at least, for the camp's supplies and the shops (a hireling costs
/// some hundreds); less for the bard, whose achievement is worth more than one more night's shopping.
const GOLD_AT_LEAST: i64 = 600;
/// How much gold the party has at least for the bard to be hired.
const GOLD_FOR_THE_BARD: i64 = 300;
/// How many times Withers is asked for a hireling, and to let one go, in a run.
const ASKS: u32 = 3;
/// How long a talk with Withers is given to bring the hireling (or take it away) before it is asked again.
const ANSWERED_IN: Duration = Duration::from_secs(45);
/// How near Withers stands for the host to be in his camp, in metres.
const CAMP: f64 = 60.0;
/// How many looks the host is given to walk up to Withers.
const WALKS: u32 = 30;

/// The hiring under way: how often Withers was asked to hire and to dismiss, when last, and how many looks the walk to him took.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hire {
    /// how many times a hireling was asked for
    hires: u32,
    /// how many times one was asked to be let go
    dismissals: u32,
    /// when Withers was last talked to for this
    asked: Option<Instant>,
    /// whether the hireling screen was answered (the hiring done, as far as the bot can tell)
    pub(crate) chosen: bool,
    /// the looks spent walking up to Withers
    walks: u32,
    /// whether it is the bard who was asked for last (the achievement "Busker")
    bard: bool,
}

/// The hirelings of the party now (none, nearly always).
fn in_party(player: &mut Player) -> Result<Vec<&'static str>, BridgeError> {
    let asks: Vec<Value> = HIRELINGS.iter().map(|h| json!({ "query": "IsPartyMember", "args": [h, 0, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(HIRELINGS.iter().zip(answers).filter(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64).is_some_and(|n| n != 0)).map(|(h, _)| *h).collect())
}

/// Whether a hireling is about: in the party, or counted hired by the story (one in its camp).
fn present(player: &mut Player) -> Result<bool, BridgeError> {
    if !in_party(player)?.is_empty() {
        return Ok(true);
    }
    for flag in HIRED {
        if player.bridge.flag(flag, crate::play::story::NULL_GUID)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the hireling screen, where it comes up, is one the bot asked for (a hireling is to be chosen in it): the hiring is asked of
/// Withers and not yet seen through.
pub(crate) fn hiring(player: &Player) -> Hiring {
    let h = &player.story.upkeep.hire;
    let ours = !h.chosen && (player.story.errand == Some(TO_HIRE) || h.hires > 0 && h.asked.is_some_and(|t| t.elapsed() < ANSWERED_IN));
    match (ours, h.bard) {
        (false, _) => Hiring::Nobody,
        (true, false) => Hiring::Anybody,
        (true, true) => Hiring::TheBard,
    }
}

/// Whether the errand with Withers is ours and was seen through: the hireling came, or went. (Seen through, the talk is left: his
/// hirelings' menu comes back after each answer, and "Dismiss a hireling." would be given again and again to "There is no one to
/// dismiss.".)
fn seen_through(player: &mut Player) -> Result<Option<bool>, BridgeError> {
    let errand = player.story.errand;
    if errand != Some(TO_HIRE) && errand != Some(TO_DISMISS) {
        return Ok(None);
    }
    let here = present(player)?;
    if here {
        player.story.upkeep.hire.chosen = true;
    }
    Ok(Some(here == (errand == Some(TO_HIRE))))
}

/// In the talk with Withers, the errand's answers kept in step with what was done: once the hireling has come, nothing more is asked
/// of him for it, and once it has gone, the talk is left.
pub(crate) fn steer(player: &mut Player) -> Result<(), BridgeError> {
    if seen_through(player)? == Some(true) {
        log_info!(LOG, "the hireling {}: Withers' talk is left", if player.story.errand == Some(TO_HIRE) { "has come" } else { "is let go" });
        player.story.errand = None;
    }
    Ok(())
}

/// In camp: hires a hireling of Withers while Steam lacks the achievement and the party can spare the gold, then lets it go again; and the
/// bard, kept for as long as it plays in the streets for the achievement "Busker" ([`busk`]). The step, or None when there is nothing to do
/// (the achievements had and no hireling about, Withers not in this camp, no gold to spare, asked [`ASKS`] times already).
pub(crate) fn step(player: &mut Player, host: &str) -> Result<Option<Step>, BridgeError> {
    // (On the first pass of a run nothing is taken up yet that could tell whether the bard is wanted.)
    if player.story.current().is_none() {
        return Ok(None);
    }
    let played = busk::wanted(player);
    let along = in_party(player)?;
    if played && along.contains(&busk::BARD) {
        return Ok(None);
    }
    let h = &player.story.upkeep.hire;
    if !played && along.is_empty() && h.hires == 0 && player.steam.had(OUTSOURCING) || h.hires >= ASKS && h.dismissals >= ASKS {
        return Ok(None);
    }
    if played && player.story.upkeep.hire.bard && !along.is_empty() {
        log_info!(LOG, "the hireling who came is {along:?}, not the bard: let go again, and nobody plays in the streets");
        player.story.upkeep.busk.give_up();
    }
    match seen_through(player)? {
        Some(false) if player.story.upkeep.hire.asked.is_some_and(|t| t.elapsed() < ANSWERED_IN) => return Ok(Some(Step::Waited("Withers is asked about hirelings".into()))),
        Some(_) => player.story.errand = None,
        None => {}
    }
    let wanted = if present(player)? {
        player.story.upkeep.hire.chosen = true;
        // (Let go at once: the achievement comes with the hiring itself, Steam's cache a moment later.)
        if player.story.upkeep.hire.dismissals >= ASKS {
            return Ok(None);
        }
        TO_DISMISS
    } else {
        let h = &player.story.upkeep.hire;
        if h.hires >= ASKS || !played && (h.chosen || player.steam.had(OUTSOURCING)) {
            return Ok(None);
        }
        let gold = player.bridge.query("PartyGetGold", &[json!(host), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_i64)).unwrap_or(0);
        if gold < if played { GOLD_FOR_THE_BARD } else { GOLD_AT_LEAST } {
            return Ok(None);
        }
        TO_HIRE
    };
    if player.bridge.distance(host, WITHERS)?.is_none_or(|d| d > CAMP) {
        return Ok(None);
    }
    if !travel::walk_up(player, host, WITHERS, crate::play::story::TALK_NEAR, TALK_AT_MOST, "Withers' hirelings")? {
        player.story.upkeep.hire.walks += 1;
        if player.story.upkeep.hire.walks > WALKS {
            log_info!(LOG, "no way up to Withers for a hireling: left for this run");
            let h = &mut player.story.upkeep.hire;
            (h.hires, h.dismissals) = (ASKS, ASKS);
            return Ok(None);
        }
        player.story.upkeep.last_night = Some(Instant::now() - super::NIGHT_PACE + WALK_PACE);
        return Ok(Some(Step::Acted("walking up to Withers for a hireling".into())));
    }
    let h = &mut player.story.upkeep.hire;
    h.walks = 0;
    h.asked = Some(Instant::now());
    if wanted == TO_HIRE {
        h.hires += 1;
        (h.chosen, h.bard) = (false, played);
        if played {
            log_info!(LOG, "asking Withers for his bard (the achievement \"{}\"), to be let go again once it has played for its hundred coins", busk::BUSKER);
        } else {
            log_info!(LOG, "asking Withers for a hireling (the achievement \"{OUTSOURCING}\"), to be let go again at once");
        }
    } else {
        h.dismissals += 1;
        log_info!(LOG, "asking Withers to let the hireling go (it was hired for an achievement, and has played its part)");
    }
    player.story.errand = Some(wanted);
    player.asked = Some(Instant::now());
    player.bridge.talk(WITHERS, host)?;
    Ok(Some(Step::Acted(format!("talked to Withers to {} a hireling", if wanted == TO_HIRE { "hire" } else { "dismiss" }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as a dialog shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect()
    }

    #[test]
    fn withers_is_asked_for_a_hireling_and_the_least_missed_makes_room() {
        let menu = offered(&["1. Where's Arabella gone?", "2. I need to resurrect someone.", "4. I would like to talk about hirelings.", "5. Can you help me change my class? (100)", "6. Leave."]);
        assert_eq!(choose(&menu, TO_HIRE, &[]), Some(2), "his hirelings, though `NEVER` keeps them out of any other talk");
        let hirelings = offered(&["Recruit a hireling. (200)", "Dismiss a hireling.", "Reset or change your class.", "I'd like to talk about something else.", "Leave."]);
        assert_eq!(choose(&hirelings, TO_HIRE, &[]), Some(0), "the recruiting, for its price");
        assert_eq!(choose(&hirelings, TO_DISMISS, &[]), Some(1), "and the dismissing, once one is hired");
        let swap = offered(&["I'll replace Astarion.", "Have them take Shadowheart's place.", "I'll leave Lae'zel behind.", "I can leave Wyll behind.", "All right. Forget it."]);
        assert_eq!(choose(&swap, TO_HIRE, &[]), Some(2), "Lae'zel makes room, never the healer or the avatar");
        assert_eq!(choose(&offered(&["I would like to dismiss Tilda.", "Never mind."]), TO_DISMISS, &[]), Some(0));
        assert_eq!(choose(&menu, &[], &[]).map(|i| menu[i].text.as_str()).filter(|t| t.contains("hirelings")), None, "never of the bot's own will");
    }
}
