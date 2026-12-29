//! The camp's company: the people and creatures that can join the party's camp besides its companions (Withers, Volo, Scratch the
//! dog, the owlbear cub, Arabella, Halsin, Jaheira, the gnome, the Nightsong, Isobel, Minthara and the rest). Most join by the story's own
//! doing (a rescue, a favour, a camp night's scene on a long rest once what it asks for holds), and the walkthrough and the rests bring
//! that about; what this module does is keep the count: where the party is in its camp, it looks at who stands there, and tells (to the
//! log, now and then) who is in camp, who lives elsewhere, and who is lost, so that what is still to bring home is known.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::walkthrough::{self, Goal};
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
pub(crate) const COMPANY: [(&str, &str); 22] = [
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
    // (The user's wish, 2026-12-16: Boo lives, or a save is loaded.)
    ("Boo", walkthrough::BOO),
];

/// Those who stand by the party in the last battle, or follow it for a while before, and belong to no camp: they live till then as the
/// company does. (The user's wish, 2026-12-16: each of them follows, is a friend and lives, or a save is loaded. The strange ox had been
/// fought and killed the day before over one answer, and nothing looked at it.)
const ALLIES: [(&str, &str); 31] = [
    ("the strange ox", walkthrough::OX),
    ("Omeluum", "S_GLO_SocietyOfBrilliance_MindFlayer_1f9937ef-9207-4db6-a833-e4083d571f53"),
    ("Hope", "S_LOW_RealHope_1947e869-a95d-43c6-81f7-b4c4f90d95ce"),
    ("Zanner Toobin", "S_LOW_GondianWorker08_Leader_3607ec31-f939-41aa-a7d2-e32f8c46979d"),
    ("Counsellor Florrick", "S_GLO_Desire_8b9fa503-7205-4ddd-bdfa-bfaa781d9ea9"),
    ("Yurgir", "S_GLO_Orthon_1dc8091d-2af6-4d33-9268-998ef266d19c"),
    ("Rolan", "S_GLO_Prodigy_b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b"),
    ("Inspector Valeria", "S_GLO_HollyphantDetective_acf70307-3bb9-4b91-b894-fa2120916f58"),
    ("the Gur's leader", walkthrough::ULMA),
    ("Nine-Fingers", "S_LOW_Guildhall_NineFingers_ef1b7a12-6439-470a-885c-fa47851728cd"),
    ("Dammon", "S_DEN_Weaponsmith_e2ad06ec-8034-479a-9f69-b86faea6dc79"),
    ("Zevlor", "S_DEN_TieflingLeader_475200ee-cc3c-4dbe-84b1-1820c02ea26a"),
    ("Mol", "S_DEN_ThiefHideoutLeader_c8ab1ca6-96bb-467e-91c9-af87bc4d3925"),
    ("Voss", "S_GLO_GithKnight_2adce2df-0799-49dc-b867-ba7ca21e9aea"),
    // (Sovereign Spaw, not Glut, the brooding one: Glut turns on the party when his war on Spaw's circle is refused, and is put down
    // for the quest ("put down Glut"); with him on this list a save was loaded after each kill, and the fight was fought again,
    // 2026-12-19.)
    ("the sovereign of the myconids", "S_UND_MyconidSovereign_ea0f222f-eaad-4d83-bbcd-cbae51ccf265"),
    ("Us", "S_TUT_Lab_TrappedDevourer_6ca92237-eb1e-4ed8-a1ee-18b3bef21558"),
    ("the Emperor", "S_GLO_Emperor_73d49dc5-8b8b-45dc-a98c-927bb4e3169b"),
    // (The small folk the first two acts' quests save, among them most of the game's "Leave no one behind" list (Bex, Cal, Danis, Lakrissa,
    // Lia) and Wulbren, whom Barcus is talked into replacing: each one the walkthrough already guards and names by its own objective, here
    // with the rest, so that one who dies anyway, by a blow, a blast or a quest's failing, is had back by a save like all the others. Where
    // the story itself kills them if the party is late, the death is one to let be (see [`PAST_SAVING`]). The user's wish, 2026-12-20: as
    // many allies alive as possible.)
    ("Nadira", NADIRA),
    ("Findal", FINDAL),
    ("Mirkon", MIRKON),
    ("Lia", LIA),
    ("Cal", CAL),
    ("Danis", DANIS),
    ("Bex", BEX),
    ("Lakrissa", LAKRISSA),
    ("Wulbren", WULBREN),
    // (Benryn, the half-elf pinned under the beam in the burning inn of Waukeen's Rest, whom the quest "Rescue the Trapped Man" saves: he was found dead
    // at the Rest with the flag of his freeing set, and the party walked up to his body and back for minutes, 2026-12-20. The user: "code it such that next
    // time save him": the inn burns him if it burns down with him under the beam, so the party, once it has seen him alive, has him back by a save.)
    ("Benryn", walkthrough::BENRYN),
    // (The four of the achievement "Leave No One Behind" (GLO_Achievements_Gustav.txt, Quest24: fifteen tieflings, none dead at the credits) that no other line here
    // names: the grove's second leader, its two trainees and the tiefling of the hill.)
    ("the grove's second leader", "S_DEN_BackupLeader_b304e07d-019c-4ec6-b5ea-c4ccb29ed892"),
    ("the grove's first trainee", "S_DEN_Trainee_001_1f839ad2-2bcb-47d2-8de9-db7a1fb5d67f"),
    ("the grove's second trainee", "S_DEN_Trainee_002_bd7f31a6-98e8-46cd-97be-4347fa45d387"),
    ("the tiefling of the hill", "S_DEN_Tiefling_011_77439e86-3f60-4456-bd55-931e2f45654f"),
];

/// Nadira, the tiefling at the telescope on the look-out hill east of the grove's gate.
const NADIRA: &str = "S_GLO_Stargazer_cd442e20-a6de-4497-ac51-8466433a758e";
/// The druid Findal, whom the goblin scouts beat down in the passage under the grove.
const FINDAL: &str = "S_DEN_ScoutCaptive_f5b5819f-1636-4f2e-82bb-709522cc399f";
/// Mirkon, the boy the harpies sing to on the cove's shore.
const MIRKON: &str = "S_DEN_CharmedKid_3b92c689-6024-4446-a6c9-584e9e8d77ca";
/// Lia, Rolan's sister.
const LIA: &str = "S_GLO_ProdigySister_44d09b0b-0568-456c-b18d-559a0a3f981d";
/// Cal, Rolan's brother.
const CAL: &str = "S_GLO_ProdigyBrother_d0187724-c0e2-4019-a01d-a03ee8153f1b";
/// Danis, who waits in Moonrise's prison for Bex.
const DANIS: &str = "S_GLO_YoungLover_01_dd9178e7-1e3f-43bc-8a38-666dfcac7d0c";
/// Bex, who waits at the Last Light Inn for Danis.
const BEX: &str = "S_GLO_YoungLover_02_dcf597c0-36c5-4c81-957a-6fe9fca50a68";
/// Lakrissa, the tiefling of the grove, held in Moonrise's prison with the others.
const LAKRISSA: &str = "S_DEN_Tiefling_010_23129d6c-8d39-4a4c-a4f6-cfc6637b597c";
/// Wulbren Bongle, the Ironhands' leader.
const WULBREN: &str = "S_GLO_Wulbren_2d70edbf-1a70-4047-8099-48f3e75d93bf";
/// Set when the first act's goblin leaders are dead: the grove's peace is over, and what the story does with those still in its
/// quests' toils is done (Act1_DEN_GoblinScouts.txt:222-243, Act1_DEN_Misc.txt:1114-1128).
const LEADERS_DEAD: &str = "GOB_State_LeadersAreDead_a1c5b01f-4b7f-47ab-82b0-d24d9c6d8bc6";
/// Set when the Nightsong's fate is decided: the prison below Moonrise is purged of all who are left in it (`PROC_MOO_Assault_PurgePrison`).
const NIGHTSONG_FATE: &str = "SHA_NightsongPrison_State_NightsongFateDecided_4a61bbda-83ef-2738-e366-d3d3a4fa75e3";
/// Set when the first of the prisoners takes the way out of the cells.
const JAILBREAK_STARTED: &str = "MOO_Jailbreak_Event_StartedJailbreak_4f376a54-949f-433c-b079-4ec14239ee6d";

/// Deaths the story brings about once a time has passed that no save after it can mend: who, the flag that tells the
/// time has passed, and the flag that tells they were saved before it (then a death is one to take back as ever).
const PAST_SAVING: [(&str, &str, &str); 11] = [
    // (Minthara, left in Moonrise's prison past the Nightsong's freeing, dies at the debrief after Ketheric's fall
    // (Act2_SCE_MintharaFollowUp.txt): the bot loaded save after save for her, back towards the fight with him.)
    ("Minthara", NIGHTSONG_FATE, "MOO_MintharaFate_State_ToCamp_4e0701b1-c16d-4017-8be6-5781c3c682f4"),
    // (The first act's folk the story kills as the goblin leaders fall, if their rescue is not done by then: Findal, unhealed, as the
    // scouts' script moves on; Mirkon, with the harpies still alive; Nadira, with the bugbear still at her.)
    ("Findal", LEADERS_DEAD, "DEN_GoblinScouts_State_SavedDruid_3152e5bf-5767-9b96-1997-72f4ca1b4fb5"),
    ("Mirkon", LEADERS_DEAD, "DEN_HarpyMeal_State_HarpyEncounterOver_48fd55cd-a79a-8b4a-8dd6-901910b5d739"),
    ("Nadira", LEADERS_DEAD, "DEN_BugbearNinja_Dead_cc673032-ad3b-484e-b2cb-57f67c901b3d"),
    // (Whoever is left in the cells when the Nightsong's fate is decided is purged with the prison; once the jailbreak has begun, those
    // who died in it died by the party's own failing, and are had back.)
    ("Lia", NIGHTSONG_FATE, JAILBREAK_STARTED),
    ("Cal", NIGHTSONG_FATE, JAILBREAK_STARTED),
    ("Danis", NIGHTSONG_FATE, JAILBREAK_STARTED),
    ("Lakrissa", NIGHTSONG_FATE, JAILBREAK_STARTED),
    ("Wulbren", NIGHTSONG_FATE, JAILBREAK_STARTED),
    // (Alfira, dead by the Dark Urge's own hands as it slept: the story's doing, on whichever night it falls, unless another bard came in her place
    // (Act1_ORI_DarkUrge.txt).)
    ("Alfira", "ORI_DarkUrge_State_MurderedAlfiraOrAlternativeInSleep_1b2a9aa5-7cc1-42d3-98d1-a254d612c37a", "ORI_DarkUrge_MurderOfAlfira_Alternative_1904d9ba-7d71-4f02-8c3c-cd57d7e0606d"),
    // (The Emperor, refused the stones: he goes over to the brain and is fought atop it. He is the party's again in no story, but where he had them.)
    ("the Emperor", "END_IllithidOptions_Event_EmperorBetrayal_411c2575-bfbc-449c-9762-edad4285aafd", "END_IllithidOptions_State_GaveStones_18e3be1a-c1c0-437e-ad0a-a1426d8830f4"),
];

/// Whether `name` has run ahead of the party for a scene of the story that has them back in it: Lae'zel, to the patrol of her people (see `walkthrough::act1::after`).
pub(crate) fn ran_ahead(player: &Player, name: &str) -> Result<bool, BridgeError> {
    use walkthrough::{PATROL_MET, RAN_AHEAD};
    Ok(name == "Lae'zel" && player.bridge.flag(RAN_AHEAD, super::NULL_GUID)? && !player.bridge.flag(PATROL_MET, super::NULL_GUID)?)
}

/// Whether `name`'s death is one the story made unavoidable long before (see [`PAST_SAVING`]): let be, not taken back.
/// (And whoever parts from the Dark Urge once it has taken its father's gift, see `walkthrough::urge`: some leave for it, and two come to kill it. One who
/// falls at its side then is had back as ever.)
pub(crate) fn past_saving(player: &Player, name: &str) -> Result<bool, BridgeError> {
    if walkthrough::urge::look(player)?.accepted {
        let fell = id_of(name).map_or(Ok(false), |id| player.bridge.is("IsDead", id))?;
        if !fell || ["Jaheira", "Minsc"].contains(&name) {
            return Ok(true);
        }
    }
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

/// Whether the companion `who` is of the party's company now, along or waiting in its camp.
pub(crate) fn of_the_team(player: &Player, who: &str) -> Result<bool, BridgeError> {
    let flag = TEAM.iter().find(|(name, _)| id_of(name).is_some_and(|id| crate::bridge::osi::same(id, who))).map(|(_, flag)| *flag);
    flag.map_or(Ok(false), |flag| player.bridge.flag(flag, super::NULL_GUID))
}

/// Whether `name` is one of the ten companions (the company's [`TEAM`]).
pub(crate) fn of_the_ten(name: &str) -> bool {
    TEAM.iter().any(|(who, _)| *who == name)
}

/// Those Orin may take from the third act's camp, each with the story flag that tells she did (Act3_GEN_OrinsAbduction.txt). It is
/// the story's own turn, at a night's rest once Gortash has spoken, and every save after it holds it again: whom she holds is had back
/// in her temple, not by a load. (Halsin's taking was answered with one older save after another, 2026-12-15.)
const TAKEN: [(&str, &str); 4] = [
    ("Halsin", "LOW_BhaalTemple_State_WasAbductedHalsin_0265b4a7-cf01-4543-ac34-2a76da85d674"),
    ("Minthara", "LOW_BhaalTemple_State_WasAbductedMinthara_d1e51161-8462-4333-8676-74b4d0384054"),
    ("Lae'zel", "LOW_BhaalTemple_State_WasAbductedLaezel_2f0ad86d-e4c7-47f9-bb8b-bb7b8f3ebc40"),
    ("Gale", "LOW_BhaalTemple_State_WasAbductedGale_74d236e1-eff9-4b73-a6e7-4e6402d5c84c"),
];

/// Who is not lost by being dead: the Nightsong rises the round after she falls, and once more when the fight is over (GLO_Nightsong.txt); only her
/// death for good, a flag of its own, is hers. (A save was loaded for her three times in Lorroakan's tower, each time as she was about to
/// get up again, 2026-12-16.)
const RISES: [&str; 1] = ["the Nightsong"];

/// Whether `who` (by GUID) is one who rises again of their own when struck dead (see [`RISES`]).
pub(crate) fn rises_again(who: &str) -> bool {
    RISES.iter().filter_map(|name| id_of(name)).any(|id| crate::bridge::osi::same(id, who))
}

/// Ends of one of the company that their being dead does not tell of, or tells too late: who, and the flag of it. (Karlach's engine burns
/// out on the docks, Gale lets the orb go off, Boo is struck down.)
const FATES: [(&str, &str); 5] = [
    ("Karlach", "ORI_Karlach_State_EngineBurnedOut_2cd8d398-d6ec-3227-2dfb-975127fb5393"),
    ("Gale", "END_BrainBattle_Event_GaleExplodedMidBattle_993173dd-a519-c8aa-67d7-b4fecfd2b5dc"),
    ("Gale", "END_FinalDecisions_Event_GaleExploded_a32e3cb5-9536-3c3e-a4d2-1837ee3b6190"),
    ("Boo", "GLO_Boo_State_Dead_547e9b0b-f638-409a-889a-e4b35374a71b"),
    (RISES[0], "SHA_Nightsong_State_PermaDefeated_d02e8ea4-dec7-4824-8117-efc075dee4ba"),
];

/// The brain is destroyed: from then on the company parts by the story's own doing (the docks, the epilogue), and nobody is had back for it.
/// (Or it is claimed, in Bhaal's name: the companions part from that host, or die by it.)
const BRAIN_GONE: [&str; 3] = [
    "END_FinalDecisions_Event_PlayerDestroyedBrain_86f3e51d-873b-204d-7328-0c982f83e623",
    "END_FinalDecisions_Event_EmperorDestroyedBrain_30d7e102-fff0-6988-70ce-9ef85112b7e9",
    "END_BrainBattle_Event_EvilFinalDecision_71617aed-6f56-ad38-5657-189de2628cc8",
];

/// The approval at which a companion leaves for good, or comes to blows (_GLO_Shared_Origins.txt, `ORI_StartLeaveDialog`).
const LEAVES_AT: i64 = -50;

/// The saves back loaded for one lost, one after another while they are lost in each: one by one at first, then in longer strides (the
/// user's wish, 2026-12-16: whoever dies or leaves is had back, from as old a save as it takes).
pub(crate) const STEPS_BACK: [i64; 12] = [0, 1, 2, 3, 4, 6, 8, 11, 15, 20, 26, 33];

/// How everybody stands at one look.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Look {
    /// those dead (none of the party's members, who are raised again)
    pub(crate) dead: Vec<&'static str>,
    /// those alive who are none of the party's members
    pub(crate) living: BTreeSet<&'static str>,
    /// the companions of the company, those Orin holds among them
    pub(crate) team: BTreeSet<&'static str>,
    /// those who came to one of their [`FATES`]
    pub(crate) fated: Vec<&'static str>,
    /// those of the company who think so ill of the host that they are about to leave (see [`LEAVES_AT`])
    pub(crate) estranged: Vec<&'static str>,
    /// what each of the company thinks of the host
    pub(crate) approvals: Vec<(&'static str, i64)>,
    /// whether the brain is destroyed (see [`BRAIN_GONE`])
    pub(crate) over: bool,
}

/// How one of the company is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loss {
    /// dead
    Dead,
    /// come to an end the story tells by a flag
    Fated,
    /// about to leave, or to come to blows, for want of approval
    Estranged,
    /// out of the company
    Left,
}

/// Everybody who may join the party or its camp, or stand by it at the end: what each is called, and who it is.
fn everybody() -> impl Iterator<Item = (&'static str, &'static str)> {
    COMPANIONS.into_iter().chain(COMPANY).chain(ALLIES)
}

/// Who `name` is.
pub(crate) fn id_of(name: &str) -> Option<&'static str> {
    everybody().find(|(known, _)| *known == name).map(|(_, id)| id)
}

/// Whether `who` (by name or by GUID) is one of the companions, the company or the allies: somebody the party never hunts down, whichever side the
/// story has them on for the moment (a quest's failing turns the Grove's people on the party as readily as the Gur).
pub(crate) fn is_ours(who: &str) -> bool {
    everybody().any(|(_, id)| crate::bridge::osi::same(id, who))
}

/// How everybody who may join stands, asked of the game in one go (None where it does not answer for all of them (loading), or where the
/// story is told to its end: the epilogue's party).
pub(crate) fn look(player: &Player, host: &str) -> Result<Option<Look>, BridgeError> {
    if player.state.level.as_deref().is_some_and(|level| level.starts_with("EPI")) {
        return Ok(None);
    }
    let flags = TEAM.iter().chain(&TAKEN).chain(&FATES).map(|(_, flag)| *flag).chain(BRAIN_GONE);
    let mut asks: Vec<Value> = flags.map(|flag| serde_json::json!({ "query": "GetFlag", "args": [flag, super::NULL_GUID, null] })).collect();
    asks.extend(everybody().flat_map(|(_, who)| [serde_json::json!({ "query": "IsDead", "args": [who, null] }), serde_json::json!({ "query": "IsPartyMember", "args": [who, 0, null] })]));
    asks.extend(TEAM.iter().filter_map(|(name, _)| id_of(name)).map(|who| serde_json::json!({ "query": "GetApprovalRating", "args": [who, host, null] })));
    let mut look = read(&player.bridge.batch(&asks)?);
    // (Those called to the last battle live through it as well: the user's wish, 2026-12-17, that every ally survives to the end. They
    // had been let fall there, as what they came for.)
    if let Some(look) = &mut look {
        look.dead.retain(|name| !RISES.contains(name));
        // (Nor one who reads dead from a land that is not the party's: the game answers so for whom it has not set on this land's stage, and
        // nothing done here took their life. Voss, left in the first act's land, read alive in the camp of the road and dead in Rivington, ten
        // seconds in: save after save was loaded for him, each older than the last, 2026-12-20.)
        if let Some(land) = player.state.level.clone() {
            let mut elsewhere = Vec::new();
            for name in &look.dead {
                let Some((_, who)) = everybody().find(|(of, _)| of == name) else { continue };
                let region = player.bridge.query("GetRegion", &[serde_json::json!(who), Value::Null])?.and_then(|a| a.get(1).and_then(Value::as_str).map(str::to_string));
                if region.is_some_and(|region| !region.is_empty() && region != land) {
                    elsewhere.push(*name);
                }
            }
            look.dead.retain(|name| !elsewhere.contains(name));
        }
    }
    Ok(look)
}

/// What the answers to [`look`]'s questions tell, in their order (None where one that must be answered was not).
fn read(answers: &[Value]) -> Option<Look> {
    let answered = |a: &Value| a.get("ok").and_then(Value::as_bool) == Some(true);
    let number = |a: &Value, arg: usize| a.pointer(&format!("/args/{arg}")).and_then(Value::as_i64);
    let (flags, rest) = answers.split_at_checked(TEAM.len() + TAKEN.len() + FATES.len() + BRAIN_GONE.len())?;
    let (standing, approvals) = rest.split_at_checked(2 * everybody().count())?;
    // (An ally whose land is not loaded yet is asked about in vain: neither alive nor dead, and the others are looked at all the same.)
    if !flags.iter().chain(standing.iter().step_by(2).take(COMPANIONS.len() + COMPANY.len())).all(answered) {
        return None;
    }
    let set: Vec<bool> = flags.iter().map(|a| number(a, 2) == Some(1)).collect();
    let (team, rest) = set.split_at(TEAM.len() + TAKEN.len());
    let (fates, brain) = rest.split_at(FATES.len());
    let mut look = Look {
        team: TEAM.iter().chain(&TAKEN).zip(team).filter(|(_, set)| **set).map(|((name, _), _)| *name).collect(),
        fated: FATES.iter().zip(fates).filter(|(_, set)| **set).map(|((name, _), _)| *name).collect(),
        over: brain.contains(&true),
        ..Look::default()
    };
    for (i, ((name, _), asked)) in everybody().zip(standing.chunks(2)).enumerate() {
        // (The party's own members are raised again. An ally who goes along with it for a while is not: the story counts them dead at once.
        // Counsellor Florrick, freed and taken along to Gortash, fell there, and no save was loaded for her, 2026-12-23.)
        let member = i < COMPANIONS.len() + COMPANY.len() && asked.get(1).and_then(|a| number(a, 2)) == Some(1);
        if !answered(&asked[0]) || member {
            continue;
        }
        if number(&asked[0], 1) == Some(1) {
            look.dead.push(name);
        } else {
            look.living.insert(name);
        }
    }
    let rated = TEAM.iter().zip(approvals).filter(|((name, _), a)| answered(a) && look.team.contains(name));
    look.approvals = rated.filter_map(|((name, _), a)| Some((*name, number(a, 2)?))).collect();
    let ill = TEAM.iter().zip(approvals).filter(|(_, a)| answered(a) && number(a, 2).is_some_and(|approval| approval <= LEAVES_AT));
    look.estranged = ill.map(|((name, _), _)| *name).filter(|name| look.team.contains(name)).collect();
    Some(look)
}

/// Who of the company is lost by this `look`, and how: one seen alive before and dead now, one come to a fate of theirs, one about to
/// leave, or one who left (`parting`: the objective under way asks it to). Nobody who was let be; once the brain is gone, only those
/// whom their fate took.
pub(crate) fn lost(kept: &Kept, look: &Look, parting: Option<&str>) -> Option<(&'static str, Loss)> {
    let missed = |name: &&'static str| !kept.let_be.contains(*name);
    let fated = look.fated.iter().copied().find(missed).map(|name| (name, Loss::Fated));
    if look.over {
        return fated;
    }
    let dead = look.dead.iter().copied().filter(|name| kept.alive.contains(name)).find(missed).map(|name| (name, Loss::Dead));
    let estranged = look.estranged.iter().copied().find(missed).map(|name| (name, Loss::Estranged));
    dead.or(fated).or(estranged).or_else(|| departed(kept, &look.team, parting).map(|name| (name, Loss::Left)))
}

/// Whether `name`, for whom a save was loaded, is lost in it too.
pub(crate) fn still_lost(kept: &Kept, look: &Look, name: &str) -> bool {
    look.dead.contains(&name) || look.fated.contains(&name) || look.estranged.contains(&name) || (kept.departed == Some(name) && !look.team.contains(name))
}

/// Which of the [`STEPS_BACK`] to load first for one lost for the `times`-th time: further back than the one they were had back by if
/// that was a moment ago (`doomed`: which it was), and one further for each time past the second.
pub(crate) fn first_step(times: u32, doomed: Option<usize>) -> usize {
    doomed.map_or(0, |step| step + 1).max(usize::try_from(times.saturating_sub(2)).unwrap_or(0)).min(STEPS_BACK.len() - 1)
}

/// Those who joined late and are of the company now: turned on the party, they are had back as the first six are.
pub(crate) fn joined_late(kept: &Kept) -> Vec<&'static str> {
    ["Minthara", "Minsc"].into_iter().filter(|name| kept.team.contains(name)).filter_map(id_of).collect()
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
    /// what each of the company thought of the host then
    pub(crate) approvals: Vec<(&'static str, i64)>,
    /// the origin companions of the company at the last look (forgotten when a save is loaded)
    pub(crate) team: BTreeSet<&'static str>,
    /// the land the company was last looked at in: who is of it is taken afresh in another (Halsin, a guest of the camp in the
    /// cursed lands, is not of the company in the first act's: the journey back to them was taken back after seventeen seconds
    /// for him, 2026-12-14, and never made again)
    pub(crate) land: Option<String>,
    /// when the party was first seen in that land, and whether it has fought there since
    pub(crate) arrived: Option<(Instant, bool)>,
    /// one that left the company, being had back
    pub(crate) departed: Option<&'static str>,
    /// one seen out of the company at the last look and not yet taken for gone: a scene clears the flag for a moment (the
    /// githyanki's talk at the pass chokepoint did, and the save loaded for it met the same talk again), so it takes a second
    /// look, [`crate::play::LASTING_EVERY`] later, to see the same one gone
    pub(crate) leaving: Option<&'static str>,
    /// one found lost, and which of the [`STEPS_BACK`] was loaded to have them back
    pub(crate) lost: Option<(&'static str, usize)>,
    /// the newest save as that was seen (a quicksave or not, and its number): one made since holds the loss
    pub(crate) before: Option<(bool, u64)>,
    /// one had back, by which of them, and when: lost again at once, the save is from too late
    pub(crate) back: Option<(&'static str, usize, Instant)>,
    /// how often a save was loaded for each, in all
    pub(crate) times: std::collections::BTreeMap<&'static str, u32>,
    /// those no save loaded brought back: let be
    pub(crate) let_be: BTreeSet<&'static str>,
    /// when they were last looked at
    pub(crate) looked: Option<Instant>,
    /// when the prison's captives were last looked at (see `Player::never_leave_the_jailed_to_die`)
    pub(crate) jailed_looked: Option<Instant>,
    /// when the Emperor's tadpole was last looked at (see `Player::never_eat_the_gift`)
    pub(crate) gift_looked: Option<Instant>,
}

/// What is kept of the company across runs: one who died or left while the bot was not looking is missed by the next.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// the land they were last looked at in
    #[serde(default)]
    pub land: Option<String>,
    /// the companions of the company then
    #[serde(default)]
    pub team: BTreeSet<String>,
    /// those seen alive then
    #[serde(default)]
    pub alive: BTreeSet<String>,
    /// those no save brought back
    #[serde(default)]
    pub let_be: BTreeSet<String>,
}

impl Kept {
    /// What is kept of it across runs.
    pub(crate) fn record(&self) -> Record {
        let names = |of: &BTreeSet<&'static str>| of.iter().map(|name| name.to_string()).collect();
        Record { land: self.land.clone(), team: names(&self.team), alive: names(&self.alive), let_be: names(&self.let_be) }
    }

    /// Takes up what a run before this one kept.
    pub(crate) fn restore(&mut self, record: &Record) {
        let known = |names: &BTreeSet<String>| everybody().map(|(name, _)| name).filter(|name| names.contains(*name)).collect();
        self.land.clone_from(&record.land);
        (self.team, self.alive, self.let_be) = (known(&record.team), known(&record.alive), known(&record.let_be));
    }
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
    // (And the last battle's allies not yet won, by the game's own ledger: a line to read, the objectives are what win them.)
    let to_win = walkthrough::allies::saving::to_win(player)?;
    log_info!(LOG, "the allies of the last battle still to win: {}", or_none(&to_win.join(", ")));
    Ok(())
}

impl super::Story {
    /// Takes up again what was given up within the last `within` for having gone wrong (what has something to take it back for): an older save is being loaded.
    pub(crate) fn try_anew(&mut self, within: Duration) {
        let wrong = |name: &str| super::walkthrough::MAIN_LINE.iter().any(|o| o.name == name && !o.undo.is_empty());
        self.given_up.retain(|name, (at, _)| at.elapsed() >= within || !wrong(name));
    }

    /// Takes up again the steps of the main line left within the last `within` for want of a way to them: the party stood in a trap then, and the save from before it is being loaded. (The
    /// colony's lift and the door to its last hall were left from the vault's sunken floor, and out of it again the party had nowhere to go, 2026-12-25.)
    pub(crate) fn out_of_the_trap(&mut self, within: Duration) {
        let line = |name: &str| super::walkthrough::MAIN_LINE.iter().any(|o| o.name == name && !o.optional && !o.once && !matches!(o.goal, Goal::Explore | Goal::Hunt | Goal::Shop(_) | Goal::Prizes));
        self.given_up.retain(|name, (at, _)| at.elapsed() >= within || !line(name));
    }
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

    /// The answers to a look: the flags of these places set, these dead, and these approvals (by their place in [`TEAM`]).
    fn told_of(set: &[usize], dead: &[&str], approvals: &[(usize, i64)]) -> Vec<Value> {
        let flags = (0..TEAM.len() + TAKEN.len() + FATES.len() + BRAIN_GONE.len()).map(|i| serde_json::json!({ "ok": true, "args": ["flag", "who", i64::from(set.contains(&i))] }));
        let standing = everybody().flat_map(|(name, id)| [serde_json::json!({ "ok": true, "args": [id, i64::from(dead.contains(&name))] }), serde_json::json!({ "ok": true, "args": [id, 0, 0] })]);
        let of = |i: usize| approvals.iter().find(|(at, _)| *at == i).map_or(10, |(_, approval)| *approval);
        flags.chain(standing).chain((0..TEAM.len()).map(|i| serde_json::json!({ "ok": true, "args": ["who", "host", of(i)] }))).collect()
    }

    #[test]
    fn one_whom_orin_holds_has_not_left_the_company() {
        // (Gale is of the team; Halsin no more, and the flag of his taking is set.)
        assert_eq!(read(&told_of(&[2, TEAM.len()], &[], &[])).unwrap().team, ["Gale", "Halsin"].into());
        assert_eq!(read(&told_of(&[2], &[], &[])).unwrap().team, ["Gale"].into(), "gone of his own accord, he has");
        assert_eq!(read(&told_of(&[2], &[], &[])[..40]), None, "not all of it answered");
        assert!(TAKEN.iter().chain(&FATES).all(|(name, _)| everybody().any(|(known, _)| known == *name)));
        assert!(TEAM.iter().all(|(name, _)| id_of(name).is_some()));
    }

    #[test]
    fn whoever_dies_leaves_or_is_about_to_is_had_back() {
        let kept = Kept { alive: ["Boo", "Volo"].into(), team: ["Gale", "Minsc"].into(), ..Kept::default() };
        let of_it = [2, 9];
        let seen = |set: &[usize], dead: &[&str], approvals: &[(usize, i64)]| lost(&kept, &read(&told_of(set, dead, approvals)).unwrap(), None);
        assert_eq!(seen(&of_it, &[], &[]), None);
        assert_eq!(seen(&of_it, &["Boo"], &[]), Some(("Boo", Loss::Dead)));
        assert_eq!(seen(&of_it, &["Alfira"], &[]), None, "never seen alive");
        assert_eq!(seen(&of_it, &[], &[(2, -50)]), Some(("Gale", Loss::Estranged)));
        assert_eq!(seen(&of_it, &[], &[(0, -60)]), None, "no companion of the party's");
        assert_eq!(seen(&[2], &[], &[]), Some(("Minsc", Loss::Left)));
        let fates = TEAM.len() + TAKEN.len();
        assert_eq!(seen(&[2, 9, fates], &[], &[]), Some(("Karlach", Loss::Fated)));
        // (The brain gone, they part as the story has it; Karlach's end is taken back still.)
        assert_eq!(seen(&[fates + FATES.len()], &["Volo"], &[]), None);
        assert_eq!(seen(&[fates, fates + FATES.len()], &[], &[]), Some(("Karlach", Loss::Fated)));
    }

    #[test]
    fn an_ally_the_game_knows_nothing_of_yet_is_neither_alive_nor_dead() {
        let mut answers = told_of(&[], &["the strange ox"], &[]);
        let at = TEAM.len() + TAKEN.len() + FATES.len() + BRAIN_GONE.len() + 2 * everybody().position(|(name, _)| name == "Hope").unwrap();
        answers[at] = serde_json::json!({ "ok": false });
        let look = read(&answers).unwrap();
        assert!(!look.living.contains("Hope") && !look.dead.contains(&"Hope") && look.living.contains("Rolan"));
        let kept = Kept { alive: ["the strange ox"].into(), ..Kept::default() };
        assert_eq!(lost(&kept, &look, None), Some(("the strange ox", Loss::Dead)), "seen alive, and dead now");
        assert_eq!(lost(&Kept::default(), &look, None), None, "dead since before it was looked at");
    }

    #[test]
    fn an_ally_who_falls_in_the_party_is_lost_and_a_companion_is_raised() {
        let before = TEAM.len() + TAKEN.len() + FATES.len() + BRAIN_GONE.len();
        let fallen = |who: &str| {
            let mut answers = told_of(&[], &[who], &[]);
            let at = before + 2 * everybody().position(|(name, _)| name == who).unwrap() + 1;
            answers[at] = serde_json::json!({ "ok": true, "args": ["", 0, 1] });
            read(&answers).unwrap().dead
        };
        assert_eq!(fallen("Counsellor Florrick"), ["Counsellor Florrick"]);
        assert!(fallen("Minsc").is_empty());
    }

    #[test]
    fn the_saves_gone_back_to_are_older_and_older() {
        assert!(STEPS_BACK.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!((first_step(1, None), first_step(2, None), first_step(3, None)), (0, 0, 1));
        assert_eq!(first_step(1, Some(2)), 3, "lost again a moment after being had back");
        assert_eq!(first_step(40, None), STEPS_BACK.len() - 1);
    }

    #[test]
    fn the_company_is_remembered_across_runs() {
        let kept = Kept { alive: ["Boo"].into(), team: ["Minsc"].into(), land: Some("CTY_Main_A".into()), ..Kept::default() };
        let mut again = Kept::default();
        again.restore(&serde_json::from_value(serde_json::to_value(kept.record()).unwrap()).unwrap());
        assert_eq!((again.alive, again.team, again.land), (kept.alive, kept.team, kept.land));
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

    #[test]
    fn nobody_of_the_allies_is_named_twice() {
        let mut names: Vec<&str> = everybody().map(|(name, _)| name).collect();
        let mut ids: Vec<&str> = everybody().map(|(_, id)| id).collect();
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!((names.len(), ids.len()), (all, all), "a name or a GUID twice among the companions, the company and the allies");
    }

    /// Whether `text` ends in a GUID after an underscore: how the game names a flag or a character.
    fn guid_named(text: &str) -> bool {
        text.len() > 37 && text.is_char_boundary(text.len() - 36) && text.as_bytes()[text.len() - 37] == b'_' && text[text.len() - 36..].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
    }

    #[test]
    fn the_deaths_the_story_seals_name_real_ones_and_real_flags() {
        for (name, past, saved) in PAST_SAVING {
            assert!(id_of(name).is_some(), "{name} is none of the company");
            assert!(guid_named(past) && guid_named(saved) && past != saved, "{name}: flags of the game are named with a GUID, and differ");
        }
        let mut names: Vec<&str> = PAST_SAVING.iter().map(|(name, ..)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PAST_SAVING.len(), "the first entry of a name is the one asked");
        assert!(everybody().all(|(_, id)| guid_named(id)), "every one is named by its GUID");
    }

    /// Every source file of the crate but this one, laid end to end.
    fn other_sources() -> String {
        fn walk(dir: &std::path::Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("story/company.rs") {
                    out.push_str(&std::fs::read_to_string(&path).unwrap());
                }
            }
        }
        let mut out = String::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        out
    }

    #[test]
    fn the_small_folk_were_found_in_the_game_by_the_walkthrough_not_made_up() {
        let sources = other_sources();
        for who in [NADIRA, FINDAL, MIRKON, LIA, CAL, DANIS, BEX, LAKRISSA, WULBREN] {
            assert!(sources.contains(who), "{who} is named nowhere else: a GUID found in the game goes in with the objective or the shop that uses it");
        }
        for flag in [LEADERS_DEAD, NIGHTSONG_FATE, JAILBREAK_STARTED] {
            assert!(sources.contains(flag), "{flag} is no flag the walkthrough knows");
        }
    }

    #[test]
    fn a_death_the_story_sealed_is_let_be_and_any_other_is_had_back() {
        // (Findal killed by the story as the leaders fall, his healing not done, is let be; the same death before that is the party's own.)
        let kept = Kept { alive: ["Findal", "Cal"].into(), ..Kept::default() };
        let look = read(&told_of(&[], &["Findal", "Cal"], &[])).unwrap();
        assert_eq!(lost(&kept, &look, None), Some(("Findal", Loss::Dead)));
        let sealed = Kept { let_be: ["Findal", "Cal"].into(), ..kept };
        assert_eq!(lost(&sealed, &look, None), None, "what the story sealed is let be");
    }

    #[test]
    fn the_company_of_the_allies_is_never_hunted() {
        assert!(is_ours(NADIRA) && is_ours(WULBREN) && is_ours(walkthrough::GALE) && is_ours(walkthrough::BOO));
        assert!(!is_ours("S_GOB_DrowCommander_00000000-0000-0000-0000-000000000000"), "a character of the same name is another");
        assert!(!is_ours(""));
    }
}
