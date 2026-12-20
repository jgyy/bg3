//! The game's own ledger of the last battle's allies (`DB_END_GatherYourAllies_PotentialCharacter`, Act3c_END_GatherYourAllies.txt): who
//! each is, the flag that tells they will stand by the party, the side of the story they are on, and what in this bot answers for them
//! (the user's wish, 2026-12-20: as many allies alive as possible). The ledger is the map; the work is done where it points: the
//! walkthrough's objectives, the scenes of `dialog::allies`, and the company's rollback (`story::company`), which has a save loaded for any
//! ally who dies. Every so often the flags are asked of the game (`to_win`) and the allies still to be won are told in the log.

use serde_json::{json, Value};

use crate::bridge::BridgeError;
use crate::play::story::NULL_GUID;
use crate::play::Player;

/// Which side of the story an ally stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// those of the party's own kind: tieflings, druids, Harpers, the Guild
    Good,
    /// those who come by a bargain with the devils, Shar, the Zhentarim, the hags
    Evil,
    /// those of either
    Either,
}

/// What answers for one ally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cover {
    /// an objective of the main line, named, brings the flag about
    Walk(&'static str),
    /// answers wished for in a scene of `dialog::allies`, named by its mark, bring the flag about
    Talk(&'static str),
    /// the story's own course brings it about, and the company's rollback keeps the ally alive
    Story(&'static str),
    /// left out on purpose, for the reason: another ally of the ledger or a harm to others is the price
    Declined(&'static str),
    /// not coded yet, for the reason
    Open(&'static str),
}

impl Cover {
    /// The words that go with it.
    pub(crate) const fn note(&self) -> &'static str {
        match self {
            Cover::Walk(note) | Cover::Talk(note) | Cover::Story(note) | Cover::Declined(note) | Cover::Open(note) => note,
        }
    }
}

/// One line of the ledger.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Keeper {
    /// who stands by the party in the last battle once the flag is set
    pub(crate) who: &'static str,
    /// the flag the game checks for them (`DB_END_GatherYourAllies_PotentialCharacter`)
    pub(crate) flag: &'static str,
    /// their side
    pub(crate) side: Side,
    /// what answers for them
    pub(crate) cover: Cover,
}

/// Every ally the story counts, in the order of the third act. (Those of the Dark Urge's own, the three Bhaalists, are left out.)
pub(crate) const LEDGER: [Keeper; 29] = [
    Keeper {
        who: "Volo",
        flag: "GLO_Volo_State_AtCamp_de1cadca-2eca-4cee-a3dc-e262bbb92277",
        side: Side::Either,
        cover: Cover::Story("freed at the goblin camp, and from the Foundry's mob in the third act"),
    },
    Keeper {
        who: "Zevlor and the Hellriders",
        flag: "COL_TadpolingCentre_Event_ReleasePods_3e81dc65-eb2d-86aa-5163-28450894f868",
        side: Side::Good,
        cover: Cover::Walk("release the colony's pods for Zevlor"),
    },
    Keeper {
        who: "Wulbren and the Ironhands",
        flag: "END_GatherYourAllies_State_WulbrenGaveIronhandSupport_dd929cfa-685e-41d6-8e04-be2f1a14da98",
        side: Side::Evil,
        cover: Cover::Talk("LOW_SteelWatchFoundry_Outcome"),
    },
    Keeper {
        who: "the Gondians' Steel Watcher",
        flag: "LOW_SteelWatchFoundry_State_GainedGondianENDSupport_1bb09a8b-001d-4b43-9f39-ba89eb3aece9",
        side: Side::Good,
        cover: Cover::Walk("overload the Steel Watch's switchboard"),
    },
    Keeper { who: "Barcus Wroot", flag: "LOW_SteelWatchFoundry_BarcusIsLeader_2feaf431-1f1d-d951-7b4f-daa744985a46", side: Side::Good, cover: Cover::Talk("LOW_SteelWatchFoundry_Outcome") },
    Keeper {
        who: "Rolan",
        flag: "LOW_SorcerousSundries_State_ProdigyHasStayedAtRamazith_524ab56a-8169-4926-9105-8bcaf8c87499",
        side: Side::Good,
        cover: Cover::Walk("strike Lorroakan down in his tower"),
    },
    Keeper { who: "the owlbear cub and Dammon", flag: "CAMP_OwlbearCub_State_Friend_3b963a1c-ca06-db60-75c3-063592e84dc4", side: Side::Good, cover: Cover::Talk("CAMP_OwlbearCub_CRD_1") },
    Keeper {
        who: "Isobel and the Nightsong",
        flag: "LOW_SorcerousSundries_State_PlayersSideWithNightsong_992ec758-9536-40ce-9a45-72193c81ec1b",
        side: Side::Good,
        cover: Cover::Walk("tell Dame Aylin of Lorroakan"),
    },
    Keeper { who: "Inspector Valeria", flag: "LOW_MurderTribunal_Event_ValeriaLeavesTribunal_57a75bf2-2648-c9f8-e75e-8366c582225e", side: Side::Good, cover: Cover::Walk("send Valeria on her way") },
    Keeper {
        who: "Halsin",
        flag: "GLO_LiftingTheCurse_State_BreathHasBeenRestored_2113b54e-a140-4aa0-97ac-219fa7b7d038",
        side: Side::Good,
        cover: Cover::Walk("let Oliver give Thaniel his strength back"),
    },
    Keeper {
        who: "Shadowheart (her parents killed)",
        flag: "ORI_Shadowheart_State_Shar_KilledParents_3a3b0ecf-a1ed-4733-8548-0348befc6bac",
        side: Side::Evil,
        cover: Cover::Declined("the parents are never killed"),
    },
    Keeper { who: "Jaheira", flag: "GLO_Origin_PartOfTheTeam_Jaheira_d7d29efe-70bb-47c2-9db3-bc8a10347bc6", side: Side::Good, cover: Cover::Walk("recruit Jaheira") },
    Keeper {
        who: "Yurgir",
        flag: "LOW_Orthon_State_PromisedENDSupport_b412f8bc-1cc6-2ac9-058e-8a5d06e77c5a",
        side: Side::Evil,
        cover: Cover::Open("his farewell comes after Raphael's fall in the House of Hope, which the walkthrough only peeks into (allies/hope.rs)"),
    },
    Keeper { who: "Viconia", flag: "LOW_SharGrotto_Event_SurrenderShadowheart_bfc7f3b7-4e58-44e1-bb58-131ee77fc0ad", side: Side::Evil, cover: Cover::Declined("Shadowheart is never given up") },
    Keeper {
        who: "the Zhentarim",
        flag: "LOW_Guildhall_State_ZhentWillHelpEND_36a52d98-d9f0-4937-8d8d-e58dbf304b49",
        side: Side::Evil,
        cover: Cover::Declined("the Guild and Nine-Fingers are stood by instead: the two are exclusive"),
    },
    Keeper {
        who: "Mizora",
        flag: "CAMP_MizorasPact_State_WyllEternalPact_8da8b1fb-5aa9-8cf5-8b45-6f8ca31a1227",
        side: Side::Evil,
        cover: Cover::Open("Wyll's own choice at the camp scene, with his soul as the price"),
    },
    Keeper {
        who: "Astarion as a vampire lord",
        flag: "ORI_Astarion_State_BecameVampireLord_c446ce94-efd8-45d5-b407-284177b6b57e",
        side: Side::Evil,
        cover: Cover::Declined("the Gur are the ally: the ritual is never finished, and Astarion is spared"),
    },
    Keeper { who: "the Gur", flag: "LOW_GurFollowUp_State_PeacefulResolution_260836ee-6f67-4ea4-9e2c-ccae94a75035", side: Side::Good, cover: Cover::Walk("tell the Gur that Cazador is dead") },
    Keeper {
        who: "Arabella",
        flag: "CAMP_ArabellaPowers_State_JergalToldToLeave_3d22614e-8762-8aec-4537-9d50abb97b23",
        side: Side::Good,
        cover: Cover::Walk("send Arabella to camp and promise to find her parents"),
    },
    Keeper {
        who: "Counsellor Florrick",
        flag: "WYR_WyrmRockPrison_State_FlorrickEscaped_a84a5b16-ca29-43c3-91bf-17def670ba07",
        side: Side::Good,
        cover: Cover::Walk("lead Counsellor Florrick out to the shore"),
    },
    Keeper {
        who: "Auntie Ethel",
        flag: "LOW_BlushingMermaid_State_HagIsAllyInEND_3bb65bd3-a72f-4a43-a497-10b1501cd6a5",
        side: Side::Evil,
        cover: Cover::Declined("her deal leaves the child Vanra in her belly, to be made a hag: left to the player's own mind"),
    },
    Keeper {
        who: "Nine-Fingers and the Guild",
        flag: "LOW_Guildhall_State_NinefingersWillHelpEND_bdab2f3d-d878-4367-9519-c52117dcf915",
        side: Side::Good,
        cover: Cover::Walk("hear Nine-Fingers' thanks"),
    },
    Keeper {
        who: "the strange ox",
        flag: "LOW_DevilishOx_State_HelpedPhasmToCity_d1498063-a466-4f43-8cb5-103baa46c753",
        side: Side::Evil,
        cover: Cover::Walk("agree to carry the strange ox into the city"),
    },
    Keeper { who: "Ravengard", flag: "CAMP_Ravengard_State_RavengardInCamp_37309008-04cf-493c-8ca6-43034d331a8a", side: Side::Good, cover: Cover::Walk("hear Ravengard out in camp with Wyll") },
    Keeper {
        who: "Lorroakan",
        flag: "LOW_SorcerousSundries_State_PlayersSideWithLorroakan_24c45d86-9027-48cc-afdd-3e6bac7d5425",
        side: Side::Evil,
        cover: Cover::Declined("Aylin, Isobel and Rolan are three, and the party's own kind"),
    },
    Keeper {
        who: "Mol",
        flag: "LOW_Guildhall_State_MolHelpsPlayerInEND_5c4d5b0f-a9bb-4fe0-8003-2af9213a64b0",
        side: Side::Good,
        cover: Cover::Open("her contract lies in the House of Hope behind an infernal gem, and a failed Persuasion with her is for good"),
    },
    Keeper { who: "the kuo-toa", flag: "END_GatherYourAllies_Event_KuotoaPromisedENDSupport_099fbdae-4e4f-eecd-6747-8d5a9f59fe22", side: Side::Good, cover: Cover::Talk("UND_KuoToaGod_HighPriest") },
    Keeper {
        who: "Voss and the githyanki",
        flag: "END_VossEncounter_Event_GithReinforcementsAwarded_b5147ee9-ec6e-461e-8849-7d9af26c3d54",
        side: Side::Good,
        cover: Cover::Story("spared at the pass, and met at the High Hall (dialog::finale)"),
    },
    Keeper {
        who: "the Dark Urge's Bhaalists",
        flag: "ORI_DarkUrge_State_BhaalAccepted_904c45e0-bb06-40ed-b5d7-4f1c851b9d86",
        side: Side::Evil,
        cover: Cover::Declined("the Dark Urge's own, and the origin is not the party's"),
    },
];

/// Whether `answer` of a `GetFlag` query says the flag is set.
fn set(answer: &Value) -> bool {
    answer.get("ok").and_then(Value::as_bool) == Some(true) && answer.pointer("/args/2").and_then(Value::as_i64) == Some(1)
}

/// Who of the ledger is still to be won, by its answers (`set` for each, in order): not those the bot leaves out on purpose, nor those
/// already won; each with a note where it is not coded yet.
fn unwon(set: &[bool]) -> Vec<String> {
    LEDGER
        .iter()
        .zip(set)
        .filter(|(keeper, won)| !**won && !matches!(keeper.cover, Cover::Declined(_)))
        .map(|(keeper, _)| {
            let side = if keeper.side == Side::Evil { " [of the devils' side]" } else { "" };
            match keeper.cover {
                Cover::Open(_) => format!("{}{side} (not coded: {})", keeper.who, keeper.cover.note()),
                _ => format!("{}{side}", keeper.who),
            }
        })
        .collect()
}

/// Who of the last battle's allies is still to be won, as far as the flags go (asked of the game in one go).
pub(crate) fn to_win(player: &Player) -> Result<Vec<String>, BridgeError> {
    let asks: Vec<Value> = LEDGER.iter().map(|keeper| json!({ "query": "GetFlag", "args": [keeper.flag, NULL_GUID, null] })).collect();
    let answers = player.bridge.batch(&asks)?;
    let won: Vec<bool> = (0..LEDGER.len()).map(|i| answers.get(i).is_some_and(set)).collect();
    Ok(unwon(&won))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::story::walkthrough::MAIN_LINE;

    /// Whether `text` ends in a GUID after an underscore: how the game names a flag.
    fn guid_named(text: &str) -> bool {
        text.len() > 37 && text.is_char_boundary(text.len() - 36) && text.as_bytes()[text.len() - 37] == b'_' && text[text.len() - 36..].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
    }

    #[test]
    fn every_flag_is_one_the_game_names_and_no_ally_is_listed_twice() {
        assert!(LEDGER.iter().all(|keeper| guid_named(keeper.flag)));
        let mut who: Vec<&str> = LEDGER.iter().map(|keeper| keeper.who).collect();
        who.sort_unstable();
        who.dedup();
        assert_eq!(who.len(), LEDGER.len());
    }

    #[test]
    fn what_answers_for_an_ally_is_there() {
        for keeper in &LEDGER {
            if let Cover::Walk(name) = keeper.cover {
                assert!(MAIN_LINE.iter().any(|o| o.name == name), "{}: no objective of the main line is called {name:?}", keeper.who);
            }
            assert!(!keeper.cover.note().is_empty());
        }
    }

    #[test]
    fn the_talks_that_answer_for_an_ally_are_those_the_dialog_module_has_scenes_for() {
        let scenes = [include_str!("../../../dialog/allies.rs"), include_str!("../../../dialog/answers.rs")].join("\n");
        for keeper in &LEDGER {
            if let Cover::Talk(mark) = keeper.cover {
                assert!(scenes.contains(&format!("\"{mark}")), "{}: no scene of the dialogs is known by {mark:?}", keeper.who);
            }
        }
    }

    #[test]
    fn the_flags_still_to_be_won_are_told_but_not_those_left_out_on_purpose() {
        let none = vec![false; LEDGER.len()];
        let told = unwon(&none);
        assert!(told.iter().any(|who| who == "Rolan") && told.iter().any(|who| who.starts_with("Mol (not coded")));
        assert!(!told.iter().any(|who| who.starts_with("Lorroakan") || who.starts_with("Viconia") || who.starts_with("the Zhentarim")));
        assert!(unwon(&vec![true; LEDGER.len()]).is_empty());
        let mut some = none;
        some[1] = true;
        assert!(!unwon(&some).iter().any(|who| who.starts_with("Zevlor")));
    }

    #[test]
    fn a_flag_is_set_where_the_game_says_one_and_the_query_went_through() {
        assert!(set(&json!({ "ok": true, "args": ["flag", "who", 1] })));
        assert!(!set(&json!({ "ok": true, "args": ["flag", "who", 0] })));
        assert!(!set(&json!({ "ok": false })));
    }

    #[test]
    fn the_good_allies_of_the_ledger_are_not_left_uncoded_but_for_the_one_that_cannot_be() {
        let open: Vec<&str> = LEDGER.iter().filter(|k| matches!(k.cover, Cover::Open(_)) && k.side == Side::Good).map(|k| k.who).collect();
        assert_eq!(open, ["Mol"], "a good ally who has no cover is a gap: code it, or say why it cannot be");
    }
}
