//! The camp's company: the people and creatures that can join the party's camp besides its companions (Withers, Volo, Scratch the
//! dog, the owlbear cub, Arabella, Halsin, Jaheira, the gnome, the Nightsong, Isobel, Minthara and the rest). Most join by the story's own
//! doing (a rescue, a favour, a camp night's scene on a long rest once what it asks for holds), and the walkthrough and the rests bring
//! that about; what this module does is keep the count: where the party is in its camp, it looks at who stands there, and tells (to the
//! log, now and then) who is in camp, who lives elsewhere, and who is lost, so that what is still to bring home is known.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::walkthrough;
use crate::bridge::BridgeError;
use crate::log_info;
use crate::logging::Logger;
use crate::play::Player;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.company");

/// How often the company is counted.
const EVERY: Duration = Duration::from_secs(10 * 60);
/// How far from the host (who stands in camp) somebody still counts as being in the camp, in metres.
const CAMP_WIDE: f64 = 60.0;

/// The people and creatures that can join the camp: what each is called, and who it is.
pub(crate) const COMPANY: [(&str, &str); 21] = [
    ("Withers", "S_GLO_JergalAvatar_0133f2ad-e121-4590-b5f0-a79413919805"),
    ("Volo", "S_GLO_Volo_2af25a85-5b9a-4794-85d3-0bd4c4d262fa"),
    ("Scratch", "S_FOR_Courier_Dog_3059f69c-068d-4e28-8491-55953c027901"),
    ("the owlbear cub", "S_FOR_OwlBear_Cub_001_c66b2865-6613-4372-b97a-e330c1d75d09"),
    ("the gnome", "S_FOR_UnfortunateGnome_6e45a00b-bad2-40bb-9403-147b9e92d976"),
    ("Arabella", "S_DEN_SnakeKid_02257c1c-bbec-4ae3-9bcb-31c75a0a982f"),
    ("Halsin", "S_GLO_Halsin_7628bc0e-52b8-42a7-856a-13a6fd413323"),
    ("Minthara", "S_GOB_DrowCommander_25721313-0c15-4935-8176-9f134385451b"),
    ("Jaheira", "S_Player_Jaheira_91b6b200-7d00-4d62-8dc9-99e8339dfa1a"),
    ("Minsc", "S_Player_Minsc_0de603c5-42e2-4811-9dad-f652de080eba"),
    ("Isobel", "S_GLO_Isobel_263bfbfc-6160-46f4-a9e1-1089cdb5c211"),
    ("the Nightsong", "S_GLO_Nightsong_6c55edb0-901b-4ba4-b9e8-3475a8392d9b"),
    ("Tara the tressym", "S_GLO_Gale_Tressym_ada7ee81-829d-48c7-ba73-9c9ec191d236"),
    ("Elminster", "S_GLO_Elminster_75bb6396-1132-4064-bafe-205a3f156b9b"),
    ("Ravengard", "S_GLO_Ravengard_f6620372-ebd0-4511-a39d-8c2d4ad03f03"),
    ("Yenna", "S_GLO_Yenna_d496d903-d3d6-4314-a324-18542de77b0f"),
    // (Those who stay with the camp a while, or come to it later, as the story's camp lists have them: the user's wish,
    // 2026-12-10, that every one of them lives, the passing ones too.)
    ("Yenna's cat", "S_GLO_YennasCat_6583b752-ac47-4ae9-ab9d-d75cebaf9b71"),
    ("Mizora", "S_GLO_Wyll_Cambion_491a7686-3081-405b-983c-289ec8781e0a"),
    ("Alfira", "S_DEN_Bard_4a405fba-3000-4c63-97e5-a8001ebb883c"),
    ("Shadowheart's father", "S_LOW_ShadowheartFather_c12d561f-beae-4ef6-917e-0bec2f829449"),
    ("Shadowheart's mother", "S_LOW_ShadowheartMother_d085272a-f1d0-4ff8-a498-80728030f83e"),
];

/// Deaths the story brings about once a time has passed that no save after it can mend: who, the flag that tells the
/// time has passed, and the flag that tells they were saved before it (then a death is one to take back as ever).
const PAST_SAVING: [(&str, &str, &str); 1] = [
    // (Minthara, left in Moonrise's prison past the Nightsong's freeing, dies at the debrief after Ketheric's fall
    // (Act2_SCE_MintharaFollowUp.txt): the bot loaded save after save for her, back towards the fight with him.)
    ("Minthara", "SHA_NightsongPrison_State_NightsongFateDecided_4a61bbda-83ef-2738-e366-d3d3a4fa75e3", "MOO_MintharaFate_State_ToCamp_4e0701b1-c16d-4017-8be6-5781c3c682f4"),
];

/// Whether `name`'s death is one the story made unavoidable long before (see [`PAST_SAVING`]): let be, not taken back.
pub(crate) fn past_saving(player: &Player, name: &str) -> Result<bool, BridgeError> {
    for (who, past, saved) in PAST_SAVING {
        if who == name {
            return Ok(player.bridge.flag(past, super::NULL_GUID)? && !player.bridge.flag(saved, super::NULL_GUID)?);
        }
    }
    Ok(false)
}

/// The companions who may join the party besides those of the company above.
/// (Those of the first three out of the party, waiting in camp, too: one killed there was never looked at.)
const COMPANIONS: [(&str, &str); 6] = [
    ("Astarion", walkthrough::ASTARION),
    ("Wyll", walkthrough::WYLL),
    ("Karlach", walkthrough::KARLACH),
    ("Gale", walkthrough::GALE),
    ("Shadowheart", walkthrough::SHADOWHEART),
    ("Lae'zel", walkthrough::LAEZEL),
];

/// The origin companions, each with the story flag set while it is of the party's company: in the party, waiting in its
/// camp, or journeying on separately.
const TEAM: [(&str, &str); 10] = [
    ("Shadowheart", "GLO_Origin_PartOfTheTeam_Shadowheart_7f9ac9e8-1e8d-4bf8-8716-68215f0f066e"),
    ("Lae'zel", "GLO_Origin_PartOfTheTeam_Laezel_57d93a1d-4400-4307-845f-25d9a250d332"),
    ("Gale", "GLO_Origin_PartOfTheTeam_Gale_4f1acb3b-17e8-4036-a43c-fc6ee2828061"),
    ("Astarion", "GLO_Origin_PartOfTheTeam_Astarion_24ae9cee-0516-47c6-8291-cb143256264d"),
    ("Wyll", "GLO_Origin_PartOfTheTeam_Wyll_24e24ca7-3446-440b-b645-19404845e108"),
    ("Karlach", "GLO_Origin_PartOfTheTeam_Karlach_b1e6f12a-600a-4e2e-9871-b08a9fe3a617"),
    // (And those who join later: Halsin leaves at the second act's end unless the shadow curse is lifted.)
    ("Halsin", "GLO_Origin_PartOfTheTeam_Halsin_77382f4f-8302-4642-b6ba-6f0bc8acf5c3"),
    ("Jaheira", "GLO_Origin_PartOfTheTeam_Jaheira_d7d29efe-70bb-47c2-9db3-bc8a10347bc6"),
    ("Minthara", "GLO_Origin_PartOfTheTeam_Minthara_fa0e4e0b-08f9-4094-bfed-5205481c683c"),
    ("Minsc", "GLO_Origin_PartOfTheTeam_Minsc_3510cd49-7ff6-475c-829b-d4d68a07b085"),
];

/// Those Orin may take from the third act's camp, each with the story flag that tells she did (Act3_GEN_OrinsAbduction.txt). It is
/// the story's own turn, at a night's rest once Gortash has spoken, and every save after it holds it again: whom she holds is had back
/// in her temple, not by a load. (Halsin's taking was answered with one older save after another, 2026-12-15.)
const TAKEN: [(&str, &str); 4] = [
    ("Halsin", "LOW_BhaalTemple_State_WasAbductedHalsin_0265b4a7-cf01-4543-ac34-2a76da85d674"),
    ("Minthara", "LOW_BhaalTemple_State_WasAbductedMinthara_d1e51161-8462-4333-8676-74b4d0384054"),
    ("Lae'zel", "LOW_BhaalTemple_State_WasAbductedLaezel_2f0ad86d-e4c7-47f9-bb8b-bb7b8f3ebc40"),
    ("Gale", "LOW_BhaalTemple_State_WasAbductedGale_74d236e1-eff9-4b73-a6e7-4e6402d5c84c"),
];

/// Which of the origin companions are of the company now, those Orin holds among them (None where the game does not answer for all of
/// them).
pub(crate) fn of_the_team(player: &Player) -> Result<Option<BTreeSet<&'static str>>, BridgeError> {
    let asks: Vec<Value> = TEAM.iter().chain(&TAKEN).map(|(_, flag)| serde_json::json!({ "query": "GetFlag", "args": [flag, super::NULL_GUID, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    Ok(named_by(&answers))
}

/// The names whose flag, of [`TEAM`]'s and then [`TAKEN`]'s in that order, is told as set (None where one was not answered).
fn named_by(answers: &[Value]) -> Option<BTreeSet<&'static str>> {
    if answers.len() != TEAM.len() + TAKEN.len() || answers.iter().any(|a| a.get("ok").and_then(Value::as_bool) != Some(true)) {
        return None;
    }
    Some(TEAM.iter().chain(&TAKEN).zip(answers).filter(|(_, a)| a.pointer("/args/2").and_then(Value::as_i64) == Some(1)).map(|((name, _), _)| *name).collect())
}

/// Who of the company at the last look has left it since, neither let be nor sent on its own way (`parting`: the
/// objective under way asks it to).
pub(crate) fn departed(kept: &Kept, team: &BTreeSet<&'static str>, parting: Option<&str>) -> Option<&'static str> {
    let parting_name = parting.and_then(|who| COMPANIONS.iter().chain(&COMPANY).map(|&(name, id)| (name, id)).chain([("Gale", walkthrough::GALE)]).find(|(_, id)| *id == who).map(|(name, _)| name));
    kept.team.iter().copied().find(|name| !team.contains(name) && !kept.let_be.contains(name) && parting_name != Some(*name))
}

/// Who of those who may join has been seen alive, and who is being had back (see `Player::never_lose_a_follower`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    /// those seen alive at the last look
    pub(crate) alive: BTreeSet<&'static str>,
    /// the origin companions of the company at the last look (forgotten when a save is loaded)
    pub(crate) team: BTreeSet<&'static str>,
    /// the land the company was last looked at in: who is of it is taken afresh in another (Halsin, a guest of the camp in the
    /// cursed lands, is not of the company in the first act's: the journey back to them was taken back after seventeen seconds
    /// for him, 2026-12-14, and never made again)
    pub(crate) land: Option<String>,
    /// one that left the company, being had back
    pub(crate) departed: Option<&'static str>,
    /// one seen out of the company at the last look and not yet taken for gone: a scene clears the flag for a moment (the
    /// githyanki's talk at the pass chokepoint did, and the save loaded for it met the same talk again), so it takes a second
    /// look, [`crate::play::LASTING_EVERY`] later, to see the same one gone
    pub(crate) leaving: Option<&'static str>,
    /// one found dead, and how many saves have been loaded to have them back
    pub(crate) lost: Option<(&'static str, i64)>,
    /// one had back alive, how many saves back, and when: lost again at once, the save is from too late
    pub(crate) back: Option<(&'static str, i64, Instant)>,
    /// how often a save was loaded for each, in all
    pub(crate) times: std::collections::BTreeMap<&'static str, u32>,
    /// those no save loaded brought back: let be
    pub(crate) let_be: BTreeSet<&'static str>,
    /// when they were last looked at
    pub(crate) looked: Option<Instant>,
}

/// Who is dead, and who lives, of those who may join.
pub(crate) type Standing = (Vec<&'static str>, BTreeSet<&'static str>);

/// Of everyone who may join the party or its camp and is none of its members now (those are raised again): who is dead
/// and who lives. None where the game does not answer for all of them (loading).
pub(crate) fn dead_and_living(player: &Player) -> Result<Option<Standing>, BridgeError> {
    let all: Vec<(&'static str, &'static str)> = COMPANIONS.into_iter().chain(COMPANY).collect();
    let asks: Vec<Value> =
        all.iter().flat_map(|(_, who)| [serde_json::json!({ "query": "IsDead", "args": [who, null] }), serde_json::json!({ "query": "IsPartyMember", "args": [who, 0, null] })]).collect();
    let answers = player.bridge.batch(&asks)?;
    if answers.len() != asks.len() || answers.iter().step_by(2).any(|a| a.get("ok").and_then(Value::as_bool) != Some(true)) {
        return Ok(None);
    }
    let yes = |k: usize, arg: usize| answers.get(k).and_then(|a| a.pointer(&format!("/args/{arg}"))).and_then(Value::as_i64) == Some(1);
    let mut dead = Vec::new();
    let mut living = BTreeSet::new();
    for (i, (name, _)) in all.iter().enumerate() {
        if yes(2 * i + 1, 2) {
            continue;
        }
        if yes(2 * i, 1) {
            dead.push(*name);
        } else {
            living.insert(*name);
        }
    }
    Ok(Some((dead, living)))
}

/// Where one of the company stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Whereabouts {
    /// in the camp (near the host, who stands in it)
    InCamp,
    /// alive on the stage, this many metres from the host
    Elsewhere(f64),
    /// not on the stage (not come yet, or gone)
    Away,
    /// dead
    Fallen,
}

/// Where somebody is, given whether they are dead, on the stage, and how far from the host.
pub(crate) fn whereabouts(dead: bool, on_stage: bool, distance: Option<f64>) -> Whereabouts {
    match (dead, on_stage, distance) {
        (true, _, _) => Whereabouts::Fallen,
        (_, false, _) | (_, _, None) => Whereabouts::Away,
        (_, true, Some(d)) if d <= CAMP_WIDE => Whereabouts::InCamp,
        (_, true, Some(d)) => Whereabouts::Elsewhere(d),
    }
}

/// The count told in words: who is in camp, who is elsewhere (with the way off), who is away, who has fallen.
pub(crate) fn told(found: &[(&str, Whereabouts)]) -> String {
    let of =
        |keep: &dyn Fn(&Whereabouts) -> bool, show: &dyn Fn(&str, &Whereabouts) -> String| -> String { found.iter().filter(|(_, w)| keep(w)).map(|(n, w)| show(n, w)).collect::<Vec<_>>().join(", ") };
    let in_camp = of(&|w| *w == Whereabouts::InCamp, &|n, _| n.to_string());
    let elsewhere = of(&|w| matches!(w, Whereabouts::Elsewhere(_)), &|n, w| if let Whereabouts::Elsewhere(d) = w { format!("{n} ({d:.0} m)") } else { n.to_string() });
    let away = of(&|w| *w == Whereabouts::Away, &|n, _| n.to_string());
    let fallen = of(&|w| *w == Whereabouts::Fallen, &|n, _| n.to_string());
    format!("in camp: {}; elsewhere: {}; not here: {}; fallen: {}", or_none(&in_camp), or_none(&elsewhere), or_none(&away), or_none(&fallen))
}

/// A list's words, or "none" for none.
fn or_none(list: &str) -> &str {
    if list.is_empty() {
        "none"
    } else {
        list
    }
}

/// Counts the camp's company, where the host stands in camp (now and then), and tells it in the log.
pub(crate) fn report(player: &mut Player, host: &str) -> Result<(), BridgeError> {
    if player.story.upkeep.company_at.is_some_and(|t| t.elapsed() < EVERY) {
        return Ok(());
    }
    player.story.upkeep.company_at = Some(Instant::now());
    let mut asks = Vec::new();
    for (_, who) in COMPANY {
        asks.push(serde_json::json!({ "query": "IsDead", "args": [who, null] }));
        asks.push(serde_json::json!({ "query": "IsOnStage", "args": [who, null] }));
        asks.push(serde_json::json!({ "query": "GetDistanceTo", "args": [who, host, null] }));
    }
    let answers = player.bridge.batch(&asks)?;
    let at = |i: usize, k: usize, arg: usize| answers.get(3 * i + k).filter(|a| a.get("ok").and_then(Value::as_bool) == Some(true)).and_then(|a| a.pointer(&format!("/args/{arg}")));
    let found: Vec<(&str, Whereabouts)> = COMPANY
        .iter()
        .enumerate()
        .map(|(i, (name, _))| (*name, whereabouts(at(i, 0, 1).and_then(Value::as_i64) == Some(1), at(i, 1, 1).and_then(Value::as_i64) == Some(1), at(i, 2, 2).and_then(Value::as_f64))))
        .collect();
    log_info!(LOG, "the camp's company: {}", told(&found));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_stands_near_the_host_in_camp_is_in_camp() {
        assert_eq!(whereabouts(false, true, Some(12.0)), Whereabouts::InCamp);
        assert_eq!(whereabouts(false, true, Some(1286.0)), Whereabouts::Elsewhere(1286.0));
        assert_eq!(whereabouts(false, false, Some(5.0)), Whereabouts::Away, "off the stage, whatever the distance");
        assert_eq!(whereabouts(true, true, Some(5.0)), Whereabouts::Fallen);
        assert_eq!(whereabouts(false, true, None), Whereabouts::Away, "nowhere to measure from");
    }

    #[test]
    fn one_who_leaves_the_company_is_noticed_unless_sent_on_its_way() {
        let kept = Kept { team: ["Astarion", "Gale"].into(), ..Kept::default() };
        let now: BTreeSet<&'static str> = ["Gale"].into();
        assert_eq!(departed(&kept, &now, None), Some("Astarion"));
        assert_eq!(departed(&kept, &["Astarion"].into(), Some(walkthrough::GALE)), None, "Gale is asked to journey on");
        assert_eq!(departed(&Kept { let_be: ["Astarion"].into(), ..kept }, &now, None), None, "given up on");
    }

    #[test]
    fn one_whom_orin_holds_has_not_left_the_company() {
        let told = |set: &[usize]| -> Vec<Value> { (0..TEAM.len() + TAKEN.len()).map(|i| serde_json::json!({ "ok": true, "args": ["flag", "who", i64::from(set.contains(&i))] })).collect() };
        // (Gale is of the team; Halsin no more, and the flag of his taking is set.)
        assert_eq!(named_by(&told(&[2, TEAM.len()])), Some(["Gale", "Halsin"].into()));
        assert_eq!(named_by(&told(&[2])), Some(["Gale"].into()), "gone of his own accord, he has");
        assert_eq!(named_by(&told(&[2])[1..]), None, "not all of it answered");
        assert!(TAKEN.iter().all(|(name, _)| TEAM.iter().any(|(of_it, _)| of_it == name)));
    }

    #[test]
    fn a_member_of_the_company_gone_for_a_moment_is_not_one_who_left() {
        let kept = Kept { team: ["Lae'zel"].into(), ..Kept::default() };
        let gone: BTreeSet<&'static str> = BTreeSet::new();
        // (The first look finds her gone and the player notes it; only a second look with her gone still loads a save.)
        assert_eq!(departed(&kept, &gone, None), Some("Lae'zel"));
        assert_eq!(Kept { leaving: Some("Lae'zel"), ..kept.clone() }.leaving, departed(&kept, &gone, None), "the same one at the second look");
    }

    #[test]
    fn the_count_is_told_in_words() {
        let found = [("Withers", Whereabouts::InCamp), ("the gnome", Whereabouts::Elsewhere(1046.4)), ("Isobel", Whereabouts::Away), ("Minsc", Whereabouts::Away)];
        assert_eq!(told(&found), "in camp: Withers; elsewhere: the gnome (1046 m); not here: Isobel, Minsc; fallen: none");
    }

    #[test]
    fn every_one_of_the_company_is_named_once() {
        let mut who: Vec<&str> = COMPANY.iter().map(|(_, g)| *g).collect();
        who.sort_unstable();
        who.dedup();
        assert_eq!(who.len(), COMPANY.len());
    }
}
