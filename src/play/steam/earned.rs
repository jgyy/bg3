//! What the campaign under way has earned of the game's achievements by its own deeds, whatever the Steam account has already: read off the
//! story's events by the rules of the story's own script (`GLO_Achievements_Gustav.txt`), and kept in `memory.json`.
//!
//! (With all 54 had on the account every errand for one was left out, and nothing told whether the bot can still earn them: "although i have gotten all
//! steam achievements, make sure all achievements are properly coded there", the user, 2026-12-24.) Nothing here unlocks anything: it only listens.
//!
//! What is earned stays so, as on Steam. The marks toward one that takes several (a hundred books, four nights) belong to the save: those made after the
//! save loaded are taken back with it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::bridge::osi::guid;
use crate::bridge::Event;
use crate::log_info;
use crate::logging::Logger;

/// The logger of this module.
static LOG: Logger = Logger::new("bg3bot.earned");

/// The achievements earned once all of these flags have been set: each achievement, and the flags.
const BY_FLAGS: [(&str, &[&str]); 17] = [
    ("Descent From Avernus", &["TUT_Helm_TransponderActivated_40d32a6d-8d41-4ceb-a4e9-bbd34d0664e4"]),
    ("The Plot Thickens", &["VISITEDREGION_SCL_Main_A_f6e72539-9bc6-42e1-a20f-390f3a17ad8d"]),
    ("The City Awaits", &["VISITEDREGION_BGO_Main_A_40f06537-814f-4796-b012-5ffaa648a8d9"]),
    (
        "You Have Two Hands for a Reason",
        &["GLO_Achievement18_PlayerPettedScratch_05e73e2b-9d5f-7236-e47d-20631189b225", "GLO_Achievement18_PlayerPettedOwlbearCub_52c2d707-6797-3d40-6e22-64c330dcc7c3"],
    ),
    ("Forged in Blood and Fire", &["UND_AdamantineForge_State_HaveCrafted_2c8b9abc-a25e-fa36-c97d-1b26c5ecb8f0"]),
    (
        "Under Lock and Key",
        &[
            "MOO_Jailbreak_State_WulbrenFreed_f2b40211-ba53-43c1-a0a1-9827c5910018",
            "MOO_Jailbreak_State_SisterFreed_9c16b011-8adb-4049-9036-c530eae8795c",
            "MOO_Jailbreak_State_BrotherFreed_9313203f-2e50-4069-b0b9-808ca58d759b",
            "MOO_Jailbreak_State_FlirtyFreed_637f73fa-c9fa-4114-ac13-8b05c495cce0",
            "MOO_Jailbreak_State_LoverFreed_75a39abf-b7db-452d-991d-b158a4ea7d05",
            "MOO_Jailbreak_State_Gnome01Freed_1a3c3868-a614-43d3-a4f1-3b8e9857e8a5",
            "MOO_Jailbreak_State_Gnome02Freed_e97448ba-b0f6-457a-ba74-4cdb43964cb5",
        ],
    ),
    (
        "She Cannot Be Caged!",
        &[
            "DEN_CapturedGoblin_State_Released_63535870-e8f0-6b53-4194-0ca66bc2416e",
            "GOB_CapturedGoblin_State_Spared_28a0e5c2-ee4a-3b33-a7cc-467adb5bdb88",
            "MOO_Execution_Event_ReleasedGoblins_3cddb715-d7cc-d6ce-e166-bce7f242a240",
        ],
    ),
    ("Taking Blood", &["CRE_BloodOfLathander_State_HasBloodOfLathander_e4b75f46-166f-4347-ab33-2b34acdd4b09"]),
    ("Murder in Baldur's Gate", &["LOW_MurderTribunal_State_BecameUnholyAssassin_75ba9b20-e08b-f48e-6f70-5c93586ec729"]),
    ("Mind Blown", &["CAMP_DaisyAcknowledgement_SexWithEmperor_933959fb-958b-59bc-3d5e-31e12f619d8d"]),
    ("Repairing the Weave", &["ORI_Gale_Event_BombDisarmed_3d014e79-5595-9365-87bb-5cbb1f87fe5c"]),
    ("The Lich-Queen's Wrath", &["ORI_Laezel_State_AgreedWithVossInAct2_63f1a107-a2af-46ec-ac49-a10d0166ac2e"]),
    ("To Bloom in Darkest Night", &["ORI_Shadowheart_State_NightsongPoint_GaveNightOrchid_cd01256d-93df-4d80-8d94-1233fe16ddf6"]),
    ("Hot Date", &["ORI_Karlach_State_WentToDate_b30f31df-474f-15f3-9bfb-1fc2983c846a"]),
    ("Just a Nibble", &["ORI_Astarion_Event_LetAstarionBite_9476bf47-90ae-eeac-7500-554049ee5642"]),
    ("Loophole", &["CAMP_MizorasPact_State_WyllReleasedFromPact_79a90490-b009-507c-e0d3-f79b0bdd4cb6"]),
    ("Embrace Your Urge", &["ORI_DarkUrge_State_GivenSlayerForm_14aec5bc-1013-4845-96ca-20722c5219e3"]),
];

/// The achievements that take several marks, and how many.
const BY_COUNT: [(&str, usize); 7] =
    [("Roleplayer", 10), ("Bedrolls and Breakfast", 4), ("Dig for Victory", 5), ("Homebrewer", 3), (crate::play::story::upkeep::busk::BUSKER, 100), (BOOKWORM, 100), (PUNCH_DRUNK, 20)];

/// "Defeat the guardian of the forge without using the forge hammer."
const GRYM_FATE: &str = "A Grym Fate";
/// The achievements for somebody's death, and what must not have been seen in the fight before it: the achievement, who dies (its GUID), and the spell cast or the
/// status laid that spoils it ("" where nothing does).
const BY_DEATH: [(&str, &str, &[&str]); 7] = [
    ("Devil's in the Details", "ed103005-fd71-457d-ae6c-39654bbd8f2e", &[]),
    ("Pest Control", "e6b2f3ba-2d02-4507-8680-6047322e1a4b", &["Target_FOR_SpiderQueen_HatchEggs"]),
    (GRYM_FATE, "2a5997fc-5f2a-4a13-b309-bed16da3b255", &["UND_ADAMANTINEFORGE_HAMMERHELPER"]),
    (
        "Non-Invasive Procedure",
        "e58b8b34-038b-4858-b817-c2a8096a9381",
        &["Target_SurgeryAttack_Bonesaw_Surgeon", "Target_SurgeryAttack_Leech_Surgeon", "Target_SurgeryAttack_Syringe_Surgeon", "Target_SurgeryAttack_Trepan_Surgeon"],
    ),
    ("Penny Pincher", "3b460226-8ca2-4bbc-9bd7-8bb947aa2c06", &["Target_Summon_TollCollector", "Target_CoinDamage_TollCollector"]),
    ("Fancy Footwork", "b878a854-f790-4999-95c4-3f20f00f65ac", &["WYR_GORTASH_INCINERATOR_OVERHEATING", "WYR_GORTASH_GRENADE", "WYR_GORTASH_GRENADE_DETONATE"]),
    ("Interfectorem Draconis", "823861a5-0132-4d15-b9f1-9bac2fa2e85e", &[]),
];

/// "Read 100 books."
const BOOKWORM: &str = "Bookworm";
/// "Win 20 fights while a party member is drunk": twenty of the party's kills whose striker is drunk.
pub(crate) const PUNCH_DRUNK: &str = "Punch Drunk";
/// "Take a full long rest by using only alcohol": the story lays [`HUNGOVER`] on the party for it.
pub(crate) const BOTTOMS_UP: &str = "Bottoms Up";
/// "Play fetch with Scratch", and what the dog tells the story as it brings back what was thrown (Act1a_FOR_Courier_PostEA.txt).
const FETCHED: (&str, &str) = ("Fetch Quest", "FOR_CourierDog_Fetch_ArrivedAtThrower");
/// The hangover of a night slept on nothing but alcohol (GLO_Camp.txt, `PROC_Camp_LongRest_UsedOnlyAlcohol`).
const HUNGOVER: &str = "HUNGOVER";
/// "Kill an enemy with an unarmed attack."
pub(crate) const FISTS_OF_FURY: &str = "Fists of Fury";
/// "Kill a creature with falling damage."
pub(crate) const SHOVE_OFF: &str = "Shove Off";
/// "Perform 5 weapon attacks in one turn with one character", and how many those are.
const ACTION_SURGE: (&str, usize) = ("Action Surge", 5);
/// "Defeat Ketheric without letting him consume any necromites": the boon each one eaten gives him.
const NO_FREE_LUNCHES: (&str, &str) = ("No Free Lunches", "MYRKULS_BOON");
/// The timer that runs out as Ketheric's last form falls.
const KETHERIC_FELL: &str = "COL_KethericShowdown_Death_FadeOut";
/// "Kill Orin before the ritual ends": her GUID, and the status each of its chanters bears while it lasts.
const FIRST_BLOOD: (&str, &str, &str) = ("First Blood", "bf24e0ec-a3a6-4905-bd2d-45dc8edf8101", "LOW_BHAALTEMPLE_RITUALCHANNEL");
/// "Reach level 12 with a level in each class": how many class tags one character bears then.
const EVERY_CLASS: (&str, usize) = ("Jack-of-all-Trades", 12);
/// The classes' tags, as the story names them before the GUID.
const CLASSES: [&str; 12] = ["BARBARIAN_", "BARD_", "CLERIC_", "DRUID_", "FIGHTER_", "MONK_", "PALADIN_", "RANGER_", "ROGUE_", "SORCERER_", "WARLOCK_", "WIZARD_"];
/// The tieflings none of whom dies in a playthrough that leaves no one behind (`DB_Achievements_BG3_Quest24_Tieflings`).
const TIEFLINGS: (&str, [&str; 15]) = (
    "Leave No One Behind",
    [
        "4a405fba-3000-4c63-97e5-a8001ebb883c",
        "02257c1c-bbec-4ae3-9bcb-31c75a0a982f",
        "dcf597c0-36c5-4c81-957a-6fe9fca50a68",
        "d0187724-c0e2-4019-a01d-a03ee8153f1b",
        "b304e07d-019c-4ec6-b5ea-c4ccb29ed892",
        "e2ad06ec-8034-479a-9f69-b86faea6dc79",
        "dd9178e7-1e3f-43bc-8a38-666dfcac7d0c",
        "bd7f31a6-98e8-46cd-97be-4347fa45d387",
        "23129d6c-8d39-4a4c-a4f6-cfc6637b597c",
        "44d09b0b-0568-456c-b18d-559a0a3f981d",
        "c8ab1ca6-96bb-467e-91c9-af87bc4d3925",
        "b6a3a9e9-b6eb-4c19-ab3f-4c431178fe1b",
        "1f839ad2-2bcb-47d2-8de9-db7a1fb5d67f",
        "475200ee-cc3c-4dbe-84b1-1820c02ea26a",
        "77439e86-3f60-4456-bd55-931e2f45654f",
    ],
);

/// The spells whose every blow counts for [`ACTION_SURGE`] (of any other, only one of a cast's): `DB_Achievements_BG3_Quest29_MultiAttackSpells`, by how their names begin.
const EVERY_BLOW: [&str; 24] = [
    "Projectile_MainHandAttack",
    "Projectile_HordeBreaker",
    "Projectile_Ricochet",
    "Projectile_HamstringShot",
    "Projectile_PiercingShot",
    "Projectile_MobileShooting",
    "Projectile_Headcrack",
    "Projectile_DivineStrike_Ranged",
    "Target_MainHandAttack",
    "Target_Flurry",
    "Target_Sentinel_AttackOfOpportunity",
    "Target_Charger_Attack",
    "Target_HordeBreaker",
    "Target_LungingAttack",
    "Target_DistractingStrike",
    "Target_FrenziedStrike",
    "Target_GreatWeaponMaster_BonusAttack",
    "Target_RecklessAttack",
    "Target_Topple",
    "Target_ExtraAttack",
    "Target_PolearmMaster_BonusAttack",
    "Target_StunningStrike",
    "Target_OpenHandTechnique",
    "Target_UnarmedStrike_Monk",
];
/// The causes of harm that are a weapon's blow (`DB_Achievements_BG3_Quest29_DamageCause`).
const BLOWS: [&str; 5] = ["Attack", "Offhand", "Inventory_Item_Throw", "World_Item_Throw", "WorldThrow"];
/// The unarmed blows, by how their names begin (`DB_Achievements_BG3_Quest30_UnarmedSpells`: those of the party's own and of the shapes it may take).
const UNARMED: [&str; 16] = [
    "Target_UnarmedAttack",
    "Target_ExtraAttack_Unarmed",
    "Target_UnarmedStrike_Monk",
    "Target_FlurryOfBlows",
    "Target_OpenHandTechnique",
    "Target_Claws_",
    "Target_Slam_",
    "Target_Multiattack",
    "Target_Fist_Myconid",
    "Target_RipandShred_Tiger",
    "Target_Tentacle_DisplacerBeast",
    "Target_BootOfTheGiants",
    "Target_DrunkenTechnique",
    "Target_IntoxicatingStrike",
    "Target_SoberingRealisation",
    "Target_StunningStrike_Unarmed",
];

/// The mark under which what spoils `achievement` is kept.
fn spoiler(achievement: &str) -> String {
    format!("!{achievement}")
}

/// The flags that tell how the story ended, and the mark they are kept under.
const ENDINGS: (&str, [&str; 3]) = (
    "~end",
    [
        "END_BrainBattle_Event_EvilFinalDecision_71617aed-6f56-ad38-5657-189de2628cc8",
        "ORI_DarkUrge_State_FinalDecisionForBhaal_a7683d15-4bca-4c96-a158-225acb497a8e",
        "END_General_State_PlayerIsMindFlayer_d138f537-2268-49a6-8dc4-256bd9cf5633",
    ],
);

/// What a campaign has earned: see the module's notes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Earned {
    /// the achievements earned (their English names), each with when, in milliseconds of the calendar
    #[serde(default)]
    pub had: BTreeMap<String, i64>,
    /// the marks made toward those not earned yet, each with when: what was read, slept, killed
    #[serde(default)]
    pub marks: BTreeMap<String, BTreeMap<String, i64>>,
    /// up to when the story's events were taken in, in milliseconds of the calendar (a bot started again is told them all once more)
    #[serde(default)]
    pub upto: i64,
    /// what is of a moment only
    #[serde(skip)]
    now: Now,
}

/// What of the events is of a turn, a blow or a night only.
#[derive(Debug, Clone, Default, PartialEq)]
struct Now {
    /// the spells cast, by the number the game gives the act
    acts: BTreeMap<i64, String>,
    /// who was thrown, by the act's number
    thrown: BTreeMap<i64, String>,
    /// the blows each of the party has landed in its turn (GUIDs)
    blows: BTreeMap<String, Vec<i64>>,
    /// who bears a status of [`FIRST_BLOOD`]'s ritual (GUIDs)
    chanting: BTreeSet<String>,
    /// who is drunk, and of which statuses (GUIDs)
    drunk: BTreeMap<String, BTreeSet<String>>,
    /// whether the night under way was counted
    slept: bool,
    /// whom the party killed last (GUIDs)
    killed: Vec<String>,
    /// who died of a fall last (GUIDs)
    fell: Vec<String>,
}

/// How many acts, kills and falls are kept in mind.
const KEPT: usize = 64;

/// Whether the status makes its bearer drunk (the statuses of the group `SG_Drunk`, and the drunken master's own).
fn makes_drunk(status: &str) -> bool {
    matches!(status, "DRUNK" | HUNGOVER | "GOB_FESTIVITIES_DRUNK" | "DRUNK_DRUNKEN_MASTER") || status.starts_with("DRUNK_")
}

impl Earned {
    /// Whether the achievement of this English name is earned (case ignored).
    pub(crate) fn has(&self, name: &str) -> bool {
        self.had.keys().any(|had| had.eq_ignore_ascii_case(name))
    }

    /// How many marks are made toward it.
    pub(crate) fn count(&self, name: &str) -> usize {
        self.marks.get(name).map_or(0, BTreeMap::len)
    }

    /// Notes the achievement as earned at `ms`.
    fn earn(&mut self, name: &str, ms: i64) {
        if !self.has(name) {
            log_info!(LOG, "\"{name}\" is earned in this campaign ({} by now)", self.had.len() + 1);
            self.had.insert(name.to_string(), ms);
            self.marks.remove(name);
        }
    }

    /// Makes the mark `of` toward the achievement, which `needed` of them earn.
    fn mark(&mut self, name: &str, of: &str, needed: usize, ms: i64) {
        if self.has(name) {
            return;
        }
        let marks = self.marks.entry(name.to_string()).or_default();
        marks.entry(of.to_string()).or_insert(ms);
        if marks.len() >= needed {
            self.earn(name, ms);
        }
    }

    /// Makes a mark toward one of [`BY_COUNT`].
    fn tally(&mut self, name: &str, of: &str, ms: i64) {
        if let Some((name, needed)) = BY_COUNT.iter().find(|(n, _)| *n == name) {
            self.mark(name, of, *needed, ms);
        }
    }

    /// Notes what spoils an achievement in the fight under way.
    fn spoil(&mut self, name: &str, by: &str, ms: i64) {
        if !self.has(name) && !self.marks.contains_key(&spoiler(name)) {
            log_info!(LOG, "\"{name}\" is not to be earned in this fight any more: {by}");
            self.marks.entry(spoiler(name)).or_default().insert(by.to_string(), ms);
        }
    }

    /// Whether what earns the achievement was spoilt.
    fn spoilt(&self, name: &str) -> bool {
        self.marks.contains_key(&spoiler(name))
    }

    /// The achievement spoilt in the fight under way, if one is. (But for Grym's, his fall without his forge's hammer: a campaign fights him with it. The hammer's first drop, which lets
    /// the platform down before he comes, had the fight that makes level 6 taken back as it began, three times over, 2026-12-25.)
    pub(crate) fn spoilt_fight(&self) -> Option<&'static str> {
        BY_DEATH.iter().map(|(name, _, _)| *name).chain([NO_FREE_LUNCHES.0]).find(|name| *name != GRYM_FATE && self.spoilt(name))
    }

    /// Notes the flag set.
    pub(crate) fn flag(&mut self, flag: &str, ms: i64) {
        // (By its id: the event may call it by another name.)
        let told = |known: &&&str| guid(known) == guid(flag);
        for (name, flags) in BY_FLAGS {
            if let Some(known) = flags.iter().find(told) {
                self.mark(name, known, flags.len(), ms);
            }
        }
        if let Some(known) = ENDINGS.1.iter().find(told) {
            self.marks.entry(ENDINGS.0.to_string()).or_default().insert((*known).to_string(), ms);
        }
    }

    /// The flags not known set yet of the achievements not earned: asked of the story once a start, for those set before the ledger was kept.
    pub(crate) fn flags_wanted(&self) -> Vec<&'static str> {
        let known = |name: &str, flag: &str| self.marks.get(name).is_some_and(|m| m.contains_key(flag));
        BY_FLAGS.iter().filter(|(name, _)| !self.has(name)).flat_map(|(name, flags)| flags.iter().filter(|f| !known(name, f)).copied()).collect()
    }

    /// Takes over what the party has read already, where no book is counted yet.
    pub(crate) fn books(&mut self, read_at: &BTreeMap<String, u64>) {
        if self.has(BOOKWORM) || self.count(BOOKWORM) > 0 {
            return;
        }
        for (book, at) in read_at {
            self.tally(BOOKWORM, book, i64::try_from(at.saturating_mul(1000)).unwrap_or(i64::MAX));
        }
    }

    /// A save made at `saved` (seconds of the calendar) is loaded: the marks made since are taken back.
    pub(crate) fn rewind(&mut self, saved: u64) {
        let until = i64::try_from(saved.saturating_mul(1000)).unwrap_or(i64::MAX);
        self.marks.values_mut().for_each(|of| of.retain(|_, at| *at <= until));
        self.marks.retain(|_, of| !of.is_empty());
    }

    /// The story has come to its end at `ms`, the credits rolling (`PROC_Achievements_BG3_EndingAchievementsHook`).
    fn ended(&mut self, ms: i64) {
        let seen = |flag: &str| self.marks.get(ENDINGS.0).is_some_and(|m| m.contains_key(flag));
        let (evil, for_bhaal, flayer) = (seen(ENDINGS.1[0]), seen(ENDINGS.1[1]), seen(ENDINGS.1[2]));
        self.earn("All's Well That Ends Well", ms);
        if for_bhaal {
            self.earn("Sins of the Father", ms);
        } else if evil {
            self.earn("Absolute Power Corrupts", ms);
        }
        if !evil {
            self.earn("Hero of the Forgotten Realms", ms);
            if flayer {
                self.earn("Ceremorphosis", ms);
            }
        }
        if !self.spoilt(TIEFLINGS.0) {
            self.earn(TIEFLINGS.0, ms);
        }
    }

    /// Takes in one event of the story; `ours` tells who is of the party, `fighting` whether a fight runs, `over` whether the credits have rolled at the story's end.
    pub(crate) fn hear(&mut self, e: &Event, ours: impl Fn(&str) -> bool, fighting: bool, over: bool) {
        if e.name == "bg3bot:StoryLoaded" {
            self.now = Now::default();
        }
        if e.ms < self.upto {
            // (Told once more at a start of the bot's: only what still stands is taken from it, who is drunk or chanting.)
            self.standing(e);
            return;
        }
        self.upto = e.ms;
        let ms = e.ms;
        self.standing(e);
        match e.name.as_str() {
            "FlagSet" => self.flag(e.s(0), ms),
            "TadpolePowerAssigned" => self.earn("Expand Your Mind", ms),
            "BackgroundGoalRewarded" if ours(e.s(0)) => self.tally("Roleplayer", guid(e.s(1)), ms),
            "UserCharacterLongRested" if e.i(1) == 1 && !self.now.slept => {
                self.now.slept = true;
                self.tally("Bedrolls and Breakfast", &ms.to_string(), ms);
            }
            "LongRestFinished" => self.now.slept = false,
            "DialogRollResult" if e.i(1) == 1 && e.i(3) == 1 && ours(e.s(0)) => self.earn("No Penny Required", ms),
            "CharacterJoinedParty" if e.s(0).contains("S_GLO_Hirelings_") => self.earn("Outsourcing", ms),
            "CharacterJoinedParty" if e.s(0).contains("QuasitSummon") => self.earn("Rude, Crude, and Full of Attitude", ms),
            "TagSet" if CLASSES.iter().any(|class| e.s(1).strip_prefix(class).is_some_and(|rest| rest.len() == 36)) && ours(e.s(0)) => {
                let (who, class) = (guid(e.s(0)).to_string(), e.s(1).split('_').next().unwrap_or_default().to_string());
                let of = format!("{}:{who}", EVERY_CLASS.0);
                let marks = self.marks.entry(of).or_default();
                marks.entry(class).or_insert(ms);
                if marks.len() >= EVERY_CLASS.1 {
                    self.earn(EVERY_CLASS.0, ms);
                }
            }
            "TemplatesCombined" if ours(e.s(5)) && e.s(6).starts_with("ALCH_Solution") => {
                let potion = e.s(6).split("_0").next().unwrap_or_default();
                self.tally("Homebrewer", potion.trim_end_matches(|c: char| c.is_ascii_hexdigit() || c == '-').trim_end_matches('_'), ms);
            }
            "GameBookInterfaceClosed" if ours(e.s(1)) => self.tally(BOOKWORM, guid(e.s(0)), ms),
            "EntityEvent" if e.s(1) == "FOR_CourierDog_AtPlayer" => self.earn(FETCHED.0, ms),
            "DualEntityEvent" if e.s(2) == FETCHED.1 && ours(e.s(1)) => self.earn(FETCHED.0, ms),
            "TimerFinished" if e.s(0) == KETHERIC_FELL => self.won(NO_FREE_LUNCHES.0, ms),
            "CreditsEnded" if over => self.ended(ms),
            "StatusApplied" => self.status_laid(e, &ours),
            "UsingSpellOnTarget" if ours(e.s(0)) => {
                if e.s(2).starts_with("Throw_ImprovisedWeapon") && !ours(e.s(1)) {
                    self.now.thrown.insert(e.i(5), guid(e.s(1)).to_string());
                }
                if e.s(2) == "Target_Dig" {
                    self.tally("Dig for Victory", guid(e.s(1)), ms);
                }
            }
            "CastSpell" | "CastedSpell" => self.cast(e, &ours),
            "TurnStarted" | "TurnEnded" => {
                self.now.blows.remove(guid(e.s(0)));
            }
            "AttackedBy" => self.struck(e, &ours, fighting),
            "KilledBy" if ours(e.s(1)) && !ours(e.s(0)) => {
                let victim = guid(e.s(0)).to_string();
                if self.now.acts.get(&e.i(3)).is_some_and(|spell| UNARMED.iter().any(|u| spell.starts_with(u))) {
                    self.earn(FISTS_OF_FURY, ms);
                }
                if self.now.drunk.contains_key(guid(e.s(2))) {
                    self.tally(PUNCH_DRUNK, &victim, ms);
                }
                if self.now.fell.contains(&victim) {
                    self.earn(SHOVE_OFF, ms);
                }
                keep(&mut self.now.killed, victim);
            }
            "DeathTypeChanged" if e.s(1).contains("Fall") => {
                let victim = guid(e.s(0)).to_string();
                if self.now.killed.contains(&victim) {
                    self.earn(SHOVE_OFF, ms);
                }
                keep(&mut self.now.fell, victim);
            }
            "Died" => self.died(guid(e.s(0)), ms),
            _ => {}
        }
    }

    /// Takes in who comes to bear, or bears no more, a status that counts while it lasts.
    fn standing(&mut self, e: &Event) {
        let (who, status) = (guid(e.s(0)), e.s(1));
        match e.name.as_str() {
            "StatusApplied" if status == FIRST_BLOOD.2 => {
                self.now.chanting.insert(who.to_string());
            }
            "StatusApplied" if makes_drunk(status) => {
                self.now.drunk.entry(who.to_string()).or_default().insert(status.to_string());
            }
            "StatusRemoved" => {
                if status == FIRST_BLOOD.2 {
                    self.now.chanting.remove(who);
                }
                if let Some(of) = self.now.drunk.get_mut(who) {
                    of.remove(status);
                    if of.is_empty() {
                        self.now.drunk.remove(who);
                    }
                }
            }
            _ => {}
        }
    }

    /// The fight for an achievement is won: it is earned, unless spoilt in it.
    fn won(&mut self, name: &str, ms: i64) {
        if self.marks.remove(&spoiler(name)).is_none() {
            self.earn(name, ms);
        }
    }

    /// Somebody (a GUID) died.
    fn died(&mut self, who: &str, ms: i64) {
        if let Some((name, _, _)) = BY_DEATH.iter().find(|(_, victim, _)| *victim == who) {
            self.won(name, ms);
        }
        if who == FIRST_BLOOD.1 && !self.now.chanting.is_empty() {
            self.earn(FIRST_BLOOD.0, ms);
        }
        if TIEFLINGS.1.contains(&who) {
            self.spoil(TIEFLINGS.0, who, ms);
        }
    }

    /// A status was laid on somebody.
    fn status_laid(&mut self, e: &Event, ours: &impl Fn(&str) -> bool) {
        let (who, status, ms) = (guid(e.s(0)), e.s(1), e.ms);
        if status == HUNGOVER && ours(e.s(0)) {
            self.earn(BOTTOMS_UP, ms);
        }
        if status == crate::play::state::OUT_OF_THE_AIR {
            self.earn(crate::play::combat::plans::CRASH_LANDING, ms);
        }
        if status == NO_FREE_LUNCHES.1 && who.starts_with("e9918f3e") {
            self.spoil(NO_FREE_LUNCHES.0, status, ms);
        }
        self.spoilers(status, ms);
    }

    /// Notes what `sign`, a spell cast or a status laid, spoils.
    fn spoilers(&mut self, sign: &str, ms: i64) {
        for (name, _, _) in BY_DEATH.iter().filter(|(_, _, spoils)| spoils.contains(&sign)) {
            self.spoil(name, sign, ms);
        }
    }

    /// Somebody cast a spell.
    fn cast(&mut self, e: &Event, ours: &impl Fn(&str) -> bool) {
        if ours(e.s(0)) {
            self.now.acts.insert(e.i(4), e.s(1).to_string());
            while self.now.acts.len() > KEPT {
                self.now.acts.pop_first();
            }
        } else if e.name == "CastedSpell" {
            self.spoilers(e.s(1), e.ms);
        }
        if e.name == "CastedSpell" && e.s(1) == "Projectile_GEB_Perform_TossCoin" {
            self.tally(crate::play::story::upkeep::busk::BUSKER, &format!("{}-{}", e.ms, e.seq), e.ms);
        }
    }

    /// Somebody was struck: `[struck, owner, by, type, damage, cause, act]`.
    fn struck(&mut self, e: &Event, ours: &impl Fn(&str) -> bool, fighting: bool) {
        let (act, by) = (e.i(6), e.s(2));
        if ours(e.s(0)) || !ours(by) {
            return;
        }
        if self.now.thrown.get(&act).is_some_and(|thrown| thrown != guid(e.s(0))) {
            self.earn(crate::play::combat::kit::TWO_BIRDS, e.ms);
        }
        if !fighting || e.i(4) <= 0 || !BLOWS.contains(&e.s(5)) {
            return;
        }
        let every = self.now.acts.get(&act).is_some_and(|spell| EVERY_BLOW.iter().any(|b| spell.starts_with(b)));
        let blows = self.now.blows.entry(guid(by).to_string()).or_default();
        if every || !blows.contains(&act) {
            blows.push(act);
        }
        if blows.len() >= ACTION_SURGE.1 {
            self.earn(ACTION_SURGE.0, e.ms);
        }
    }
}

/// Keeps `what` in mind, the last [`KEPT`] of them.
fn keep(list: &mut Vec<String>, what: String) {
    list.push(what);
    let over = list.len().saturating_sub(KEPT);
    list.drain(..over);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// The ledger after the events, each told a second after the one before.
    fn heard(told: &[(&str, Vec<Value>)]) -> Earned {
        let mut earned = Earned::default();
        hear(&mut earned, told, 1_000);
        earned
    }

    /// Tells `earned` the events, the first at `from` milliseconds.
    fn hear(earned: &mut Earned, told: &[(&str, Vec<Value>)], from: i64) {
        for (i, (name, args)) in (0i64..).zip(told) {
            let e = Event { seq: i + 1, name: (*name).into(), args: args.clone(), ms: from + 1_000 * i };
            earned.hear(&e, |who| who.contains("Player"), true, true);
        }
    }

    /// Somebody of the story, by a name and a GUID's first letters.
    fn being(name: &str, guid: &str) -> String {
        format!("{name}_{guid}")
    }

    #[test]
    fn a_flag_earns_what_waits_for_it_and_several_only_together() {
        let set = |flag: &str| ("FlagSet", vec![json!(flag), json!("NULL_00000000-0000-0000-0000-000000000000"), json!(0)]);
        let earned = heard(&[set(BY_FLAGS[0].1[0]), set(BY_FLAGS[3].1[0])]);
        assert!(earned.has("descent from avernus") && !earned.has("You Have Two Hands for a Reason"));
        assert_eq!(earned.count("You Have Two Hands for a Reason"), 1);
        assert!(earned.flags_wanted().contains(&BY_FLAGS[3].1[1]) && !earned.flags_wanted().contains(&BY_FLAGS[3].1[0]), "what is known is not asked");
    }

    #[test]
    fn marks_made_after_the_save_are_taken_back_and_what_is_earned_is_not() {
        let book = |n: usize| ("GameBookInterfaceClosed", vec![json!(being("BOOK", &format!("{n:036}"))), json!("S_Player_Karlach_x")]);
        let mut earned = heard(&(0..99).map(book).collect::<Vec<_>>());
        assert_eq!(earned.count(BOOKWORM), 99);
        earned.rewind(50);
        assert_eq!(earned.count(BOOKWORM), 50);
        hear(&mut earned, &(50..100).map(book).collect::<Vec<_>>(), 200_000);
        assert!(earned.has(BOOKWORM));
        earned.rewind(1);
        assert!(earned.has(BOOKWORM), "Steam keeps it too");
    }

    #[test]
    fn a_fight_spoilt_earns_nothing_and_is_free_again_afterwards() {
        let queen = being("S_FOR_Bottomless_SpiderQueen", BY_DEATH[1].1);
        let (hatch, dies) = (("CastedSpell", vec![json!(queen), json!("Target_FOR_SpiderQueen_HatchEggs"), json!(""), json!(""), json!(7)]), ("Died", vec![json!(queen)]));
        let earned = heard(&[hatch.clone(), dies.clone()]);
        assert!(!earned.has("Pest Control") && !earned.spoilt("Pest Control"));
        let mut earned = heard(&[hatch]);
        assert!(earned.spoilt("Pest Control"));
        earned.rewind(0);
        hear(&mut earned, &[dies], 10_000);
        assert!(earned.has("Pest Control"), "the save from before the eggs was loaded");
    }

    #[test]
    fn the_ball_the_dog_brings_back_to_one_of_the_party_is_a_game_of_fetch() {
        let back = |to: &str| ("DualEntityEvent", vec![json!("S_FOR_Courier_Dog"), json!(to), json!(FETCHED.1)]);
        assert!(heard(&[back("S_Player_Karlach")]).has(FETCHED.0));
        assert!(!heard(&[back("S_FOR_Courier_Ball")]).has(FETCHED.0));
    }

    #[test]
    fn five_blows_in_one_turn_a_bare_hand_a_drunken_one_and_a_foe_thrown_at_another() {
        let (me, orc, gnome) = ("S_Player_Laezel_a".to_string(), being("S_Orc", &"1".repeat(36)), being("S_Gnome", &"2".repeat(36)));
        let cast = |spell: &str, act: i64| ("CastSpell", vec![json!(me), json!(spell), json!(""), json!(""), json!(act)]);
        let blow = |act: i64| ("AttackedBy", vec![json!(orc), json!(me), json!(me), json!("Slashing"), json!(9), json!("Attack"), json!(act)]);
        let turn = ("TurnStarted", vec![json!(me)]);
        let strike = |act: i64| vec![cast("Target_MainHandAttack", act), blow(act)];
        let four: Vec<_> = std::iter::once(turn.clone()).chain((1..5).flat_map(strike)).collect();
        assert!(!heard(&four).has("Action Surge"));
        assert!(heard(&[four.clone(), strike(5)].concat()).has("Action Surge"));
        assert!(!heard(&[four, vec![turn], strike(5)].concat()).has("Action Surge"), "of two turns");
        let kill = |act: i64| ("KilledBy", vec![json!(orc), json!(me), json!(me), json!(act)]);
        assert!(heard(&[cast("Target_UnarmedAttack", 3), kill(3)]).has(FISTS_OF_FURY));
        assert!(!heard(&[cast("Target_MainHandAttack", 3), kill(3)]).has(FISTS_OF_FURY));
        let drunk = ("StatusApplied", vec![json!(me), json!("DRUNK"), json!(me), json!(1)]);
        assert_eq!(heard(&[drunk.clone(), kill(3), kill(3)]).count(PUNCH_DRUNK), 1, "nobody counts twice");
        assert_eq!(heard(&[drunk, ("StatusRemoved", vec![json!(me), json!("DRUNK"), json!(me), json!(1)]), kill(3)]).count(PUNCH_DRUNK), 0, "sober again");
        let throw = ("UsingSpellOnTarget", vec![json!(me), json!(gnome), json!("Throw_ImprovisedWeapon"), json!("throw"), json!(""), json!(8)]);
        assert!(heard(&[throw.clone(), blow(8)]).has(crate::play::combat::kit::TWO_BIRDS));
        assert!(!heard(&[throw, blow(9)]).has(crate::play::combat::kit::TWO_BIRDS));
        assert!(heard(&[kill(4), ("DeathTypeChanged", vec![json!(orc), json!("Falling")])]).has(SHOVE_OFF));
    }

    #[test]
    fn the_end_earns_by_how_it_came() {
        let set = |flag: &str| ("FlagSet", vec![json!(flag), json!(""), json!(0)]);
        let credits = ("CreditsEnded", vec![]);
        let good = heard(std::slice::from_ref(&credits));
        assert!(good.has("All's Well That Ends Well") && good.has("Hero of the Forgotten Realms") && good.has(TIEFLINGS.0) && !good.has("Ceremorphosis"));
        assert!(heard(&[set(ENDINGS.1[2]), credits.clone()]).has("Ceremorphosis"));
        let evil = heard(&[set(ENDINGS.1[0]), credits.clone()]);
        assert!(evil.has("Absolute Power Corrupts") && !evil.has("Hero of the Forgotten Realms"));
        let lost = heard(&[("Died", vec![json!(being("S_DEN_Tiefling_010", TIEFLINGS.1[8]))]), credits]);
        assert!(!lost.has(TIEFLINGS.0));
    }
}
