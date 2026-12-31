//! The dead worth a word: the bodies whose talk under speak with dead gives something a player would want (a quest carried
//! on, a stash or a key found, a password learnt), each with the answers that get it and the flags that tell it was got.
//! Read from the game's own dialogs (each question, what it needs and what it sets) and checked against bg3.wiki's list of
//! those who answer the spell (<https://bg3.wiki/wiki/Category:Available_to_Speak_with_Dead>).
//!
//! A body answers one talk only: the story tags it spoken (`CORPSE_SPOKEN`) once a question is asked, and the spell takes a
//! spoken body no more (its `TargetConditions`); five questions end any talk (GLO_SpeakWithDead.txt). So the questions that
//! get what is wanted come first, in the order that opens them, and the way out last: the rest is not asked.
//!
//! Left out: those whose talk gives nothing to keep (a name, a life story), those the party never kills (Halsin, Nettie,
//! the merchants), those whose question that matters is put only by one companion (Jaheira's Harper, Lae'zel's kin), and
//! those whose question waits on a chain of the story's own flags the bot cannot tell (the fireworks shop's owner).

/// A body with something worth asking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Body {
    /// who lies there
    pub who: &'static str,
    /// the level it lies in
    pub level: &'static str,
    /// what it tells, for the log
    pub tells: &'static str,
    /// the answers asked of it, the most wanted first (each opening the next), the way out last
    pub ask: &'static [&'static str],
    /// the flags its talk sets: with all of them set it has nothing left worth the spell
    pub told: &'static [&'static str],
    /// the flags without which the question that matters is not put to it at all
    pub needs: &'static [&'static str],
    /// the flags with any of which set what it tells is of no use any more
    pub moot: &'static [&'static str],
}

/// A body that needs nothing before its talk.
const fn body(who: &'static str, level: &'static str, tells: &'static str, ask: &'static [&'static str], told: &'static [&'static str]) -> Body {
    Body { who, level, tells, ask, told, needs: &[], moot: &[] }
}

/// The first act's wilderness, the Underdark and Grymforge.
const WILDS: &str = "WLD_Main_A";
/// The mountain pass, Rosymorn and the crèche.
const PASS: &str = "CRE_Main_A";
/// The shadow-cursed lands.
const CURSED: &str = "SCL_Main_A";
/// Rivington and Wyrm's Crossing.
const OUTSKIRTS: &str = "BGO_Main_A";
/// The Lower City.
const CITY: &str = "CTY_Main_A";

/// The party knows Halsin is missing (GLO_Tadpole_SUB_Druid "LearnedLostHalsin").
const HALSIN_MISSING: &str = "GLO_Halsin_Knows_IsMissing_c1645d76-f086-5011-e553-cc573c51478e";
/// The party knows the goblins' priestess can heal (GLO_Tadpole_SUB_Priestess "LearnPriestess").
const KNOWS_PRIESTESS: &str = "DEN_CapturedGoblin_Knows_Priestess_2ac20f1d-b8a0-4f06-a1e6-50e428a3b487";
/// The party knows the Grand Duke was taken (PLA_GrandDukeRescue).
const RAVENGARD_TAKEN: &str = "PLA_Desire_Knows_RavengardTaken_215e6f0d-d0b3-3d5c-0b0a-7cad1ef3b2af";
/// The party knows the Duke was at the inn.
const DUKE_IN_TAVERN: &str = "PLA_Tavern_Knows_DukeInTavern_00bc7d69-5e0f-1054-db30-b429f31514f7";
/// The party knows the Duke was taken to Moonrise Towers.
const DUKE_AT_TOWERS: &str = "PLA_Tavern_Knows_DukeAtTowers_1c79d47a-6054-6de3-68ec-117f76e827ee";
/// The party knows a toll collector had the tollhouse's key.
const HAD_KEY: &str = "PLA_KarlachRecruitmentTollhouse_Knows_CollectorHadKey_765d58d7-8581-4aee-959a-4fd8b468b3e8";
/// The party looks for the key to the tollhouse's locked door.
const LOOKING_FOR_KEY: &str = "PLA_KarlachRecruitmentTollhouse_State_LookingForKey_ed2e578b-7be1-4ad2-a533-2b58261b8961";
/// Kanon told where his valuables are (the story marks the spot on the map).
const KANON_VALUABLES: &str = "DEN_Kanon_Event_RevealedValuables_e951e7a4-9157-3bcf-f232-281a7890d44c";
/// The shattered duergar told of the gnomes' stash (the story shows it, and marks it).
const GNOME_STASH: &str = "UND_LoneDuergar_Knows_GnomeStash_fb6800f1-1152-be60-104d-feb2aa501c83";
/// Beldron told of the smokepowder stash.
const SMOKEPOWDER_STASH: &str = "UND_DuergarCamp_Quest_SmokepowderStash_b6cfeb13-66f2-8bbf-3d55-87c8b25264f1";
/// Nere told of the temple of Shar (Shadowheart's quest, "HeardSharTemple").
const SHAR_TEMPLE: &str = "UND_DarkJusticiars_Quest_HeardSharTemple_810cc654-76ab-4070-af16-47147dbea6b8";
/// Dhourn told the pass phrase of his memory shard.
const PASS_PHRASE: &str = "UND_PetrifiedDrow_Knows_PassPhrase_fb8b1204-9c82-46dc-b00b-f3b20a0086a1";
/// The dead zealot spoke of Ketheric Thorm (GLO_PathToMoonrise "DeadZealot").
const MENTIONED_KETHERIC: &str = "CRE_CultistUndead_Event_MentionedKetheric_df24f8b3-13a0-e77e-650d-0f0b1d931e41";
/// The dead zealot spoke of Moonrise Towers (the same).
const MENTIONED_MOONRISE: &str = "CRE_CultistUndead_Event_MentionedMOO_3f40c4f9-3290-4e5c-9c2e-4b8c70d35866";
/// The dead pilgrim spoke of the weapon in the crèche (CRE_BloodOfLathander "CorpseMentionedLathander").
const PILGRIM_WEAPON: &str = "CRE_BloodOfLathander_Event_PilgrimMentionedWeapon_0bebe65f-57a7-40b9-a440-e0327fe63df8";
/// The party knows where Thaniel is (the curse's lifting).
const KNOWS_BREATH: &str = "HAV_LiftingTheCurse_State_KnowsBreathLocation_cb21724a-b0ee-4aea-a866-2d5f6b55423c";
/// The party knows of the real Flaming Fist's hidden body (the story marks it).
const HIDDEN_CORPSE: &str = "HAV_FlamingSpy_Knows_HiddenCorpse_f30cddd1-1f88-53dd-5c4b-dd676fdfbcaf";
/// The party knows the Murder Tribunal's word of passage.
const WORD_OF_PASSAGE: &str = "LOW_MurderTribunal_Knows_WordOfPassage_839150e6-d168-4c89-a980-68b9e9f60556";
/// The party knows where the Iron Throne's submersible lies (LOW_SaveGondians).
const IRN_LOCATION: &str = "LOW_SteelWatchFoundry_State_IRNLocationDiscovered_02ea0627-74cc-486c-9d30-f96483374711";
/// Toobin told how to disable the Steel Watch's neurocitor.
const NEUROCITOR: &str = "LOW_SteelWatchFoundry_State_KnownsHowToDisableNeurocitor_0df02f4a-0d44-f355-4638-9aee2ea61fde";
/// The party knows the Stone Lord hides in the sewers (and so where Minsc is).
const STONE_LORD_LAIR: &str = "LOW_CountingHouse_Knows_StoneLordLairLocationSWDCultist_6cf33895-c356-af3c-7deb-5f2eafc0ebb5";
/// The Stone Lord is beaten: where he hides is of no use any more. (The cultist was asked for it an hour after, 2026-12-31.)
const STONE_LORD_DOWN: &str = "LOW_MinscHideout_State_StoneLordDisabled_1a138353-72eb-4442-80bf-d99baf3daa5d";
/// The Archivist told how the House of Hope's password is found (GLO_FreeOrpheus or GLO_RaphaelDeal "LearnedAboutBoudoir").
const WHERE_PASSWORD: &str = "LOW_HouseOfHope_Archivist_Event_ToldWherePassword_8dd842f4-a33c-2308-b3f0-c049b4cbc540";
/// The party knows what the Open Hand's murderer looks like.
const KILLERS_DESCRIPTION: &str = "WYR_OpenHand_Knows_KillersDescription_df386ffb-0403-5c5a-158b-25e1b1ae4387";
/// The party knows of the tunnels under the Open Hand's temple.
const TUNNELS_EXIST: &str = "WYR_OpenHand_Knows_SecretTunnelsExist_af06f863-926d-cc15-8280-9da7712eb765";
/// The party knows how the tunnels open (the story shows their stone).
const OPEN_TUNNELS: &str = "WYR_OpenHand_Knows_HowToOpenSecretTunnels_74184bb0-edd1-73a0-3d63-fe07b78c9e4b";
/// The party knows the murderer's name.
const KILLERS_NAME: &str = "WYR_OpenHand_Knows_KillersName_ce8dca23-7b94-4b18-81ef-ff40ca3d9bed";

/// The Iron Throne is no more: the way down to it is of no use.
const THRONE_SUNK: &str = "IRN_IronThrone_State_Destroyed_91795368-af06-4b56-9ac1-b78995aa9ea9";

/// Every body worth asking, by level.
pub(crate) const BODIES: &[Body] = &[
    // The first act (GOB_GoblinKing_Dead, DEN_CapturedGoblin_Dead, PLA_FlamingFist7_Dead, PLA_Tavern_Dead*1_Dead, PLA_TollCollector00*_Dead,
    // DEN_General_Dead_Kanon, UND_LoneDuergar_DeadDuergar_Dead, UND_GnomeForeman_Dead, UND_TheDrowNere_Dead, UND_PetrifiedDrow_Dead_Wizard).
    body("S_GOB_GoblinKing_11337af0-6a57-426b-a820-c4b00923dd54", WILDS, "that Halsin is missing", &["where i can find a healer", "leave."], &[HALSIN_MISSING]),
    body(
        "S_DEN_CapturedGoblin_783d7572-a846-455f-b686-247a95263ebb",
        WILDS,
        "of the goblins' priestess, who heals",
        &["can anyone in your tribe heal", "where can i find this priestess gut", "leave."],
        &[KNOWS_PRIESTESS],
    ),
    body("S_PLA_FlamingFist7_c28e5d52-8674-49a2-a60a-6e5ed47f4441", WILDS, "that the Grand Duke was taken", &["what were you doing here", "leave."], &[RAVENGARD_TAKEN]),
    body(
        "S_PLA_Tavern_DeadGoblin1_dbab2024-e7d5-4e1b-99cf-abc15c71755a",
        WILDS,
        "that the raid was for the Duke, taken to Moonrise",
        &["why did you target the inn", "where were you trying to take the duke", "leave."],
        &[DUKE_IN_TAVERN, DUKE_AT_TOWERS],
    ),
    body(
        "S_PLA_Tavern_DeadDrow1_1e367bd5-da56-4fb3-9f49-d0ecc3b45599",
        WILDS,
        "that the raid was for the Duke, taken to Moonrise",
        &["what were you trying to retrieve", "where were you trying to take the duke", "leave."],
        &[DUKE_IN_TAVERN, DUKE_AT_TOWERS],
    ),
    Body {
        needs: &[LOOKING_FOR_KEY],
        moot: &[],
        ..body("S_PLA_TollCollector_001_43421d3b-74b7-4107-b0a3-c765ee282700", WILDS, "who had the tollhouse's key", &["where is the key to the locked door", "leave."], &[HAD_KEY])
    },
    body("S_PLA_TollCollector_002_d11a407d-9d16-40f1-a4de-fce659462383", WILDS, "where the tollhouse's key is", &["do you have any valuables", "where is the tollhouse key", "leave."], &[HAD_KEY]),
    body("S_DEN_DeadLover_0126a6b5-3452-47db-a3e5-525b7deca82f", WILDS, "where his valuables are hidden", &["where do you keep your valuables", "leave."], &[KANON_VALUABLES]),
    body("S_UND_LoneDuergar_DeadDuergar_cb30e918-7cf9-405c-b2df-bf91b7432726", WILDS, "of the gnomes' stash", &["did you have anything valuable", "leave."], &[GNOME_STASH]),
    body(
        "S_UND_GnomeForeman_42abeae0-3ccd-4b02-94d7-08175b343321",
        WILDS,
        "of the smokepowder stash",
        &["did you have any valuables", "what happened to the rest of your people", "leave."],
        &[SMOKEPOWDER_STASH],
    ),
    body("S_UND_TheDrowNere_06bf05c5-216b-4eaf-91f5-8f1dd3d57f30", WILDS, "of the temple of Shar", &["what were you doing here", "where did you come from", "leave."], &[SHAR_TEMPLE]),
    body(
        "S_UND_PetrifiedDrow_Wizard_1f86d2de-db96-4662-a360-6ba5ad902fd7",
        WILDS,
        "his memory shard's pass phrase",
        &["how do i use this memory shard", "why did you argue with xargrim", "leave."],
        &[PASS_PHRASE],
    ),
    // The mountain pass and the crèche (CRE_CultistsUndead_Zealot_Dead, CRE_Pilgrim_Dead).
    body(
        "S_CRE_CultistsUndead_DeadAbsolutist_001_a001cd52-13a2-4022-8019-251e3bfeb378",
        PASS,
        "of Ketheric Thorm and Moonrise Towers",
        &["what were you doing here", "where did you come from", "why did the githyanki attack you", "leave."],
        &[MENTIONED_KETHERIC, MENTIONED_MOONRISE],
    ),
    // (Not with the Blood in the party's hands: it was asked of it for nine seconds a minute after the mace was taken, 2026-12-30.)
    Body {
        moot: &[crate::play::story::walkthrough::BLOOD_TAKEN],
        ..body(
            "S_GLO_ChokepointScout_627e03ed-d23c-42fa-90c8-1e8d6f927fd6",
            PASS,
            "of the Blood of Lathander in the crèche",
            &["how did you end up", "what did you remember", "who killed you", "what did they want with you", "leave."],
            &[PILGRIM_WEAPON],
        )
    },
    // The shadow-cursed lands (HAV_CursedFist_Dead_CursedFist, HAV_TakingIsobel_FlamingSpy_Dead).
    body("S_HAV_AncientFist_MartCullagh_378938e2-2193-49a3-a06e-8e26cc128055", CURSED, "where Thaniel is", &["thaniel", "what happened to you", "leave."], &[KNOWS_BREATH]),
    body("S_HAV_FlamingSpy_acb1dd9e-952b-4281-8e30-ec6f671493a6", CURSED, "where the real Fist's body is hidden", &["did you leave anything valuable behind", "leave."], &[HIDDEN_CORPSE]),
    // Rivington (WYR_OpenHand_FatherLorgan_Dead, WYR_OpenHand_Refugee_Dead, WYR_Flophouse_Mother_Dead).
    body(
        "S_WYR_OpenHand_Lorgan_75fd6462-4d79-4d36-8fdc-fbdd124f5722",
        OUTSKIRTS,
        "of his killer and the temple's tunnels",
        &["who killed you", "where were you attacked", "leave."],
        &[KILLERS_DESCRIPTION, TUNNELS_EXIST],
    ),
    body(
        "S_WYR_OpenHand_DeadTieflingRefugee_1fcbfb7e-931a-4297-8c28-8b8c6d703207",
        OUTSKIRTS,
        "of his killer and how the temple's tunnels open",
        &["who killed you", "where did you die", "how do i find these tunnels", "leave."],
        &[KILLERS_DESCRIPTION, OPEN_TUNNELS],
    ),
    body(
        "S_WYR_Flophouse_Mother_804e21a1-aea8-4bc7-a318-3de0b82404df",
        OUTSKIRTS,
        "her son's name: the murderer's",
        &["how did you die", "who is your son", "what does your son look like", "where can i find your son", "leave."],
        &[KILLERS_NAME],
    ),
    // The Lower City (LOW_SerialKiller_Dolor_Dead, LOW_SerialKiller_Devella_Dead, LOW_SteelWatchFoundry_Dead_*, LOW_CountingHouse_SwD_Cultist_01,
    // LOW_HouseOfHope_Archivist_SpeakWithDead).
    body(
        "S_LOW_Dolor_55837c0f-0171-4020-a4a3-dd6de7ffc134",
        CITY,
        "the Murder Tribunal's word of passage",
        // (The way in is asked of only once it told why it killed: it was left at once, twice, 2026-12-31.)
        &["what word must be spoken", "how do i get access to the murder tribunal", "why did you kill all those people", "leave."],
        &[WORD_OF_PASSAGE],
    ),
    body(
        "S_LOW_Devella_Fountainhead_048defbd-d386-4272-a5b7-40c1a9e75b81",
        CITY,
        "the Murder Tribunal's word of passage",
        &["where is this tribunal", "where did your killer go", "leave."],
        &[WORD_OF_PASSAGE],
    ),
    // (Asked with the Iron Throne sunk a quarter of an hour before, 2026-12-31.)
    Body {
        moot: &[THRONE_SUNK],
        ..body("S_LOW_DeadGondian_41a7f5e2-c2d2-4fce-9fbb-4d534993e0b3", CITY, "where the submersible lies", &["how did you die", "what did you hear", "leave."], &[IRN_LOCATION])
    },
    body("S_LOW_GondianWorker08_Leader_3607ec31-f939-41aa-a7d2-e32f8c46979d", CITY, "how the Steel Watch is stopped", &["how do i destroy the steel watch", "leave."], &[NEUROCITOR]),
    Body {
        moot: &[STONE_LORD_DOWN],
        ..body(
            "S_LOW_CountingHouse_Cultist_01_6217b97e-3715-4e88-ae20-7ba1aa9da1aa",
            CITY,
            "of the Stone Lord's lair",
            &["where can i find the stone lord", "what do you mean", "leave."],
            &[STONE_LORD_LAIR],
        )
    },
    body(
        "S_LOW_HouseOfHope_Archivist_d2d4a5ac-4a57-40dd-a317-f749146da306",
        CITY,
        "how the House of Hope's password is found",
        &["how can i get the orphic hammer", "how do i get the contract", "leave."],
        &[WHERE_PASSWORD],
    ),
];

/// The bodies of `level` worth looking at.
pub(crate) fn of_level(level: &str) -> impl Iterator<Item = &'static Body> + '_ {
    BODIES.iter().filter(move |b| b.level == level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// Whether `name` ends in a GUID, as the game names its characters and flags.
    fn guided(name: &str) -> bool {
        let Some(g) = name.get(name.len().saturating_sub(36)..) else { return false };
        name.len() > 37 && g.len() == 36 && g.chars().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_hexdigit() })
    }

    #[test]
    fn every_body_is_named_and_asked_as_the_game_has_it() {
        let mut seen = std::collections::BTreeSet::new();
        for b in BODIES {
            assert!(b.who.starts_with("S_") && guided(b.who), "{}", b.who);
            assert!(seen.insert(&b.who[b.who.len() - 36..]), "{} twice", b.who);
            assert!([WILDS, PASS, CURSED, OUTSKIRTS, CITY].contains(&b.level), "{}", b.who);
            assert!(!b.told.is_empty() && b.told.iter().chain(b.needs).all(|f| guided(f)), "{}", b.who);
            // (The way out last, and no more questions before it than a body answers. No quote marks: the game's are curly.)
            assert_eq!(b.ask.last(), Some(&"leave."), "{}", b.who);
            assert!(b.ask.len() <= 6, "{}", b.who);
            assert!(b.ask.iter().all(|a| *a == a.to_lowercase() && !a.contains(['\'', '"'])), "{}", b.who);
        }
    }

    /// A question of a body's: its words, the marks it waits on and the marks it leaves (the dialog's own flags, by name).
    type Question = (&'static str, &'static [&'static str], &'static [&'static str]);

    /// Plays out a body's talk as the game shows it (`questions`, each gone once asked) with the answers `ask` wants: the questions
    /// asked, at most five, and the marks they left.
    fn talk(questions: &[Question], ask: &[&str]) -> (Vec<&'static str>, Vec<&'static str>) {
        let (mut asked, mut marks): (Vec<&'static str>, Vec<&'static str>) = (Vec::new(), Vec::new());
        while asked.len() < 5 {
            let open: Vec<&Question> = questions.iter().filter(|(q, needs, _)| !asked.contains(q) && needs.iter().all(|n| marks.contains(n))).collect();
            let offered: Vec<Answer> = open.iter().enumerate().map(|(i, (q, _, _))| Answer { id: i as i64, text: q.to_string() }).collect();
            let Some(i) = choose(&offered, ask, &[]) else { break };
            let (q, _, sets) = open[i];
            if q.contains("Leave") {
                break;
            }
            asked.push(q);
            marks.extend_from_slice(sets);
        }
        (asked, marks)
    }

    /// The asks of the body `who` (by the start of its name).
    fn asks(who: &str) -> &'static [&'static str] {
        BODIES.iter().find(|b| b.who.starts_with(who)).map(|b| b.ask).unwrap_or_default()
    }

    #[test]
    fn the_questions_that_matter_are_put_within_the_five_a_body_answers() {
        // (CRE_Pilgrim_Dead: what she remembers opens only once she was asked how she came there.)
        let pilgrim: &[Question] = &[
            ("Where are you from?", &[], &[]),
            ("What did you remember?", &["why here"], &["WEAPON"]),
            ("<i>Leave.</i>", &[], &[]),
            ("Where can I find this Blood?", &["blood"], &[]),
            ("Who killed you?", &[], &["killer"]),
            ("How did you end up here ?", &[], &["why here"]),
            ("Who are you?", &[], &[]),
            ("What is the Blood of Lathander?", &["blood"], &[]),
            ("What did they want with you?", &["killer"], &["MOONRISE"]),
        ];
        let (asked, marks) = talk(pilgrim, asks("S_GLO_ChokepointScout"));
        assert_eq!(asked, ["How did you end up here ?", "What did you remember?", "Who killed you?", "What did they want with you?"]);
        assert!(marks.contains(&"WEAPON") && marks.contains(&"MOONRISE"));
        // (UND_PetrifiedDrow_Dead_Wizard: how the shard is used opens once he spoke of it.)
        let dhourn: &[Question] = &[
            ("Where are you from?", &[], &[]),
            ("<i>Leave.</i>", &[], &[]),
            ("Why did you argue with Xargrim?", &[], &["crystal"]),
            ("How were you petrified?", &[], &[]),
            ("Who are you?", &[], &[]),
            ("How do I use this memory shard?", &["crystal"], &["PASS PHRASE"]),
        ];
        assert_eq!(talk(dhourn, asks("S_UND_PetrifiedDrow_Wizard")).0, ["Why did you argue with Xargrim?", "How do I use this memory shard?"]);
        // (HAV_CursedFist_Dead_CursedFist: Thaniel is named only once he told what befell him.)
        let art: &[Question] = &[
            ("Thaniel? Who is that?", &["thaniel"], &["BREATH"]),
            ("<i>Leave.</i>", &[], &[]),
            ("What are you doing here?", &[], &["ketheric"]),
            ("What happened to you?", &[], &["thaniel"]),
            ("Who are you?", &[], &[]),
        ];
        assert_eq!(talk(art, asks("S_HAV_AncientFist")), (vec!["What happened to you?", "Thaniel? Who is that?"], vec!["thaniel", "BREATH"]));
        // (WYR_Flophouse_Mother_Dead: her son is named once she told how she died.)
        let ffion: &[Question] = &[
            ("What is this place?", &[], &[]),
            ("What were you doing when you died?", &[], &["seeking"]),
            ("<i>Leave.</i>", &[], &[]),
            ("Where can I find your son?", &["son"], &[]),
            ("Why did your son kill you?", &["son"], &["secret"]),
            ("Who is your son?", &["son"], &["NAME"]),
            ("How did you die?", &[], &["son"]),
            ("Who are you?", &[], &[]),
            ("What does your son look like?", &["son"], &["LOOKS"]),
        ];
        let (asked, marks) = talk(ffion, asks("S_WYR_Flophouse_Mother"));
        assert_eq!(asked.len(), 4);
        assert!(marks.contains(&"NAME") && marks.contains(&"LOOKS"));
        // (LOW_CountingHouse_SwD_Cultist_01: "below" is asked of once she said it, with the game's quote marks.)
        let feona: &[Question] = &[
            ("What did the cult want in the vaults?", &[], &[]),
            ("<i>Leave.</i>", &[], &[]),
            ("What do you mean \u{2018}below\u{2019}?", &["below"], &["LAIR"]),
            ("Where can I find the Stone Lord?", &[], &["below"]),
            ("Who are you?", &[], &[]),
        ];
        assert!(talk(feona, asks("S_LOW_CountingHouse_Cultist_01")).1.contains(&"LAIR"));
        // (LOW_SerialKiller_Dolor_Dead: the Tribunal is asked of once it spoke of becoming an Unholy Assassin.)
        let dolor: &[Question] = &[
            ("Who are you?", &[], &[]),
            ("Why did you kill all those people?", &[], &["becoming"]),
            ("Why were these targets chosen?", &[], &[]),
            ("How do I get access to the Murder Tribunal?", &["becoming"], &["WORD"]),
            ("What word must be spoken?", &["WORD"], &["SICARIUS"]),
            ("<i>Leave.</i>", &[], &[]),
        ];
        assert!(talk(dolor, asks("S_LOW_Dolor")).1.contains(&"SICARIUS"));
    }

    #[test]
    fn a_body_with_nothing_left_to_tell_is_left_at_once() {
        // (UND_LoneDuergar_DeadDuergar_Dead, its stash told of already: the way out, not a question about its trade.)
        let offered: Vec<Answer> = ["What was your profession?", "What happened to you?", "<i>Leave.</i>", "Who are you?", "Where did you come from?"]
            .iter()
            .enumerate()
            .map(|(i, t)| Answer { id: i as i64, text: t.to_string() })
            .collect();
        assert_eq!(choose(&offered, asks("S_UND_LoneDuergar"), &[]), Some(2));
    }

    #[test]
    fn a_level_has_its_own_bodies() {
        assert!(of_level(PASS).all(|b| b.level == PASS) && of_level(PASS).count() == 2);
        assert_eq!(of_level("SYS_CC_I").count(), 0);
    }
}
