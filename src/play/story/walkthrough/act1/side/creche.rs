//! The first act's side quests of the githyanki crèche's own: the zaith'isk and the three loose parasites of the infirmary (Act1b_CRE_GithInfirmary.txt).
//!
//! Every step waits for the crèche's last egg to be settled (`EGG_SETTLED`): the egg is had of its keeper in a talk that the hatchery's
//! peace is a condition of, and a crèche turned hostile sends its caretaker to his battle station (Act1b_CRE_Creche_Misc.txt:205,
//! `PROC_CRE_BattleStations`). The steps stand before the egg's own in the line, but as side matters waiting for what they need they are
//! passed over until the egg is in the pack; the line then comes back to them, ahead of "leave the githyanki crèche", with the party still
//! inside.
//!
//! The zaith'isk, the healer's machine that is to draw the parasite out (and, its three saves passed, gives the Awakened passive), is sat in
//! by the host: see `ZAITHISK_SAT` for the rolls, the odds and what is taken back.
//!
//! The captain's and the Inquisitor's chain and the astral prison come after all this, since they end in the whole crèche's turning on the party: `lathander.rs` and `inquisitor.rs`.
//!
//! Left out on purpose: the blue jay (it speaks only to who has Speak with Animals, Act1b_CRE_Exterior.txt:5) and the second Orpheus disc (a child
//! beaten by his teacher, a Persuasion check of 21, and a script that has the teacher kill the child once the party leaves the room
//! unanswered, Act1b_CRE_YouthTraining.txt:128-134).

use super::super::*;

/// The three loose parasites of the infirmary (objects/CRE_Main_A.txt:519, 149, 171): githyanki-owned, on tables of the office and the ward.
const JARS: [&str; 3] =
    ["UNI_TadpolePowerJar_000_57fb4c9e-a764-42da-83a2-34c932f02991", "UNI_TadpolePowerJar_001_19428f57-4a23-433d-bb51-9a7d996a5fe9", "UNI_TadpolePowerJar_002_1bbf5e35-7876-49ca-8562-e1f5db300611"];

/// The infirmary's healer, Ghustil Stornugoss (Act1b_CRE_GithInfirmary.txt): told of the host's parasite, she waits at the zaith'isk.
const DOCTOR: &str = "S_CRE_Doctor_c04c1977-d53f-4b5c-a29d-2e8d75024768";
/// The zaith'isk: used, it opens the dialog CRE_GithInfirmary_Device with its user in the seat (Act1b_CRE_GithInfirmary.txt:82-140).
const ZAITHISK: &str = "S_CRE_InfirmaryDevice_df843052-358f-487e-a3e2-8dafa0aaf6a6";
/// The healer waits at the zaith'isk: her talk is had (without it a use of the machine brings her in to send the party off, or, unseen by
/// her, the machine bursts with her in the room and she calls the guards, Act1b_CRE_GithInfirmary.txt:100-140, 346-356).
const DOCTOR_WAITS: &str = "CRE_GithInfirmary_State_DoctorWaitsAtDevice_2b20d248-1378-432b-88c6-f5b052107afd";
/// Somebody has sat in the zaith'isk (it is broken for good after one sitting).
const ZAITHISK_USED: &str = "CRE_GithInfirmary_State_UsedDevice_a56d58c6-2a81-4a80-a4f6-4f73f254b40c";
/// The healer believed what she was told after the machine burst, and lets the party go: the last line of the sitting that went well.
const DOCTOR_SATISFIED: &str = "CRE_GithInfirmary_State_ResolvedPeacefully_ec41c5a1-3552-dd6a-395a-1b3427f55c78";
/// The healer has gone for her guards: her ambush (the door locked, four githyanki and the infirmary turned on the party,
/// Act1b_CRE_GithInfirmary.txt:358-418).
const GUARDS_CALLED: [&str; 1] = ["CRE_GithInfirmary_State_DoctorTriesToCallGuards_b3ba07b1-b9c4-4919-a7c9-dd28ffe5f83e"];
/// What the sitting must not end in, each taken back by the last save: the healer gone for her guards, the three lost saves (on the
/// sitter: -2 to Intelligence, Wisdom or Constitution for good, a status `party::LASTING` loads back too, Act1b_CRE_GithInfirmary.txt:42-44,
/// 482-488), and the machine burst with her in the room but out of the talk (the same ambush, 346-356).
const ZAITHISK_LOST: [&str; 5] = [
    GUARDS_CALLED[0],
    "CRE_GithInfirmary_Event_DamageBrainINT_75d34f4d-9c2b-4a24-ae37-1f97ed7e3c5f",
    "CRE_GithInfirmary_Event_DamageBrainWIS_af9dce87-4534-413d-9b54-2e8db6857216",
    "CRE_GithInfirmary_Event_DamageBrainCON_bf6318b5-50eb-44b6-80ae-4e451440df6e",
    "CRE_GithInfirmary_State_DeviceExplodedWithDoctorInRoom_8b271ff1-d7d4-488d-bd52-eef67865f61c",
];

/// The objective of the healer's talk.
const DOCTOR_TALK: &str = "tell the infirmary's healer of the host's parasite";
/// The objective of the sitting.
const ZAITHISK_SITTING: &str = "sit in the zaith'isk";

/// The healer's answers (dialog CRE_GithInfirmary_Doctor): the parasite owned up to plainly, by whichever of her greetings, so that she
/// goes to wait at the machine. Never "Actually... Maybe I'll come back later." (she goes for help: the ambush), nor the parasite passed
/// off as a friend's or the questions of the merely curious (Deception and Persuasion rolls that lead nowhere the party wants). (Her second
/// greeting, "You were interested in the zaith'isk" (91607b45), has the host say "I have a tadpole of my own needs removing. Can you help with
/// that?" (0fe93120): no word of the list took it for her way, the healer was talked to twice about her machine and dissection and given up,
/// 2026-12-19; and "Is that thing's host still alive?" (aa624693) leads to the plain "Unfortunately, yes." (dd1895d9).)
const DOCTOR_HEARD: (&[&str], &[&str]) = (
    &[
        "i am lae'zel of k'liir",
        "i have waited long for this",
        "can you help me get rid of it",
        "it was me all along",
        "i have a confession",
        "i've got a tadpole of my own",
        "i have a tadpole of my own",
        "tadpole of my own needs removing",
        "tadpole needs removing",
        "i've been infected and require purification",
        "knows how to remove tadpoles",
        "i have first-hand knowledge",
        "i haven't told you everything",
        "you want the truth? i'm infected",
        "unfortunately, yes",
        "too long. just get this thing out of me",
        "you have my thanks",
        "is that thing's host still alive",
    ],
    &[
        "come back later",
        "asking for a friend",
        "my friend is infected",
        "keen to learn",
        "never seen one up close",
        "merely curious",
        "not me personally",
        "fetch them",
        "not yet",
        "what are you talking about",
        "leave you to it",
        "stare blankly",
        "speak on my behalf",
        "long, complicated words",
        "mime every disgusting stage",
    ],
);

/// The sitting's answers (dialog CRE_GithInfirmary_Device; bg3.wiki/wiki/Zaith%27isk). The host lies down and makes the three saves,
/// whoever is in the seat making them (`ExcludeCompanionsOptionalBonuses` off: what is on the sitter counts): Intelligence against 12
/// ("Seek the tadpole", "Focus the device on your tadpole" without the healer), Wisdom against 15 ("Guide the device closer"), and one of
/// 18 by the sitter's class where it has one, else Constitution ("Keep going. Complete the extraction."): a warlock's patron, a bard's,
/// paladin's or sorcerer's line on Charisma, a cleric's, druid's or monk's on Wisdom, a wizard's on Intelligence, a barbarian's rage on
/// Constitution with advantage (the DCs: Act1_Challenging 12, Act1_Hard 15, Act1_VeryHard 18, DifficultyClasses.lsx). The machine then
/// bursts whatever came of them, and the healer, who wanted the parasite alive, is lied to: "You're wrong. The parasite's dead."
/// (Deception against 15) or the Performance of a mind wrecked (15); her doubts answered any other way, or the lie failed, she goes for
/// her guards. No way out of the seat is taken: each leads to "Shout for help." (Intelligence lost) or to the healer's suspicion all the
/// same. Where Lae'zel is in the party her own moment comes first (dialog CRE_GithInfirmary_Device_OM_Laezel_COM): the host goes first
/// ("Stand back. I'm going first.", then Persuasion against 10), since a companion in the seat fails every save.
///
/// The odds (2026-12-18, Wyll at the fifth level: Intelligence 13, Wisdom 10 proficient, Charisma 19 proficient; Shadowheart Wisdom 19,
/// Charisma 8): each try (a save loaded per lost one, `play::undo`, ten at most) passes the three saves and the lie one time in fourteen
/// bare, one in five with the party's point of inspiration (failed dice of a talk are rolled again, `dialog::again`, and a load gives the
/// point back), with Guidance on the lie (`guided`) as well. Over the eleven tries: some 55 in a hundred bare, 92 with one point, 99 with
/// Bless on the sitter too (see the TODO below). The host sits rather than Shadowheart: her saves are better (one in seven against one in
/// nine) but her Charisma of 8 loses the healer's check six times in ten, where Wyll's loses it four.
const ZAITHISK_SAT: (&[&str], &[&str]) = (
    &[
        "lie down in the device",
        "i'm infected too",
        "get it out of me",
        "seek the tadpole",
        "focus the device on your tadpole",
        "guide the device closer",
        "bring the device closer",
        "your patron",
        "harmonise with the tadpole",
        "oathbound magics",
        "follow the strange magic",
        "flood the creature",
        "flood it with power",
        "ancient magic",
        "feed on your rage",
        "complete the extraction",
        "complete your purification",
        "the parasite's dead",
        "pretend the zaith'isk",
        "stand back. i'm going first",
        "i have ably commanded this party",
        "you would still be hunting for this place",
    ],
    &[
        "step away",
        "get out of the chair",
        "get out now",
        "free yourself",
        "shout for help",
        "succumb to the machine",
        "the parasite lives, yes",
        "tried to kill me",
        "pursue the visions",
        "go ahead, lae'zel",
        "step forward and be cleansed",
        "back off, or i will",
        "out of my way",
    ],
);

/// The step that takes up the specimen `jar` where it lies (as `walkthrough::tadpoles` does: owned, so taken only out of sight, and only once
/// the crèche's egg is settled).
const fn jar(name: &'static str, jar: &'static str) -> Objective {
    Objective { optional: true, unwatched: true, needs: Some(&EGG_SETTLED), ..plain(name, "CRE_Main_A", Goal::Take(jar), Done::Destroyed(jar)) }
}

/// Its objectives, in order.
pub(crate) const LINE: &[Objective] = &[
    // The zaith'isk (Act1b_CRE_GithInfirmary.txt; bg3.wiki/wiki/Zaith%27isk), before the infirmary's parasites are taken from under the
    // healer's eyes. Her talk first: it has her wait at the machine, so that she is in the sitting's talk and no ambush follows the burst.
    // A lost save, or the healer gone for her guards, loads the save made as the sitting began (the one after her talk, when a minute has
    // passed since the last; else the one before it, and her talk, had twice at most, ends the tries). The sitter is the host, whose
    // Charisma the healer's check wants as well; the point of inspiration a load gives back is spent on a failed save (`dialog::again`).
    Objective {
        optional: true,
        needs: Some(&EGG_SETTLED),
        prefer: DOCTOR_HEARD.0,
        avoid: DOCTOR_HEARD.1,
        undo: &GUARDS_CALLED,
        ..plain(DOCTOR_TALK, "CRE_Main_A", Goal::Talk(DOCTOR), Done::Either(&Done::Flag(DOCTOR_WAITS), &Done::Flag(ZAITHISK_USED)))
    },
    // TODO(ability checks: the generic roller and pre-check buffs of `dialog`, once they land). Before the host uses the machine, on the
    // host: Bless (`Target_Bless`, Shadowheart, a slot of the first level) or else Resistance (`Target_Resistance`, her cantrip), a d4 on
    // each of the three saves (statuses BLESS and RESISTANCE; bg3.wiki/wiki/Resistance_(cantrip)); Warding Bond (`Target_WardingBond`,
    // hers too, a slot of the second level, no concentration), +1 on each; a Potion of Heroism drunk by the host (OBJ_Potion_Of_Heroism:
    // another d4 on saves, no concentration; none in the party's packs on 2026-12-18, sold at times by the crèche's own A'jak'nir Jeera,
    // CRE_Expeditioner_Trade). Each try's odds, with one point of inspiration (none): bare 0.21 (0.07), Bless 0.36 (0.14), with Warding
    // Bond 0.43 (0.18), with the potion as well 0.61 (0.30). Bless and Resistance are both her concentration, so one of them only, and the
    // Guidance for the healer's Deception (or Performance) against 15 must then be the host's own cast (Wyll knows it), not hers (`guided`
    // takes the first of the party who knows it: she would drop the Bless). Enhance Ability and Guidance do nothing for saves (Eagle's
    // Splendour would give the lie advantage, but costs her the Bless: the worse trade, 0.10 a try against 0.14). The roller stays the host
    // (no speaker hook wanted): the saves are the sitter's, and so is the check after them. Every failed roll of the sitting is worth a
    // point of inspiration (already so: a talk's). No worn item of the party's adds to these saves (no Ring or Cloak of Protection,
    // Safeguard Shield or Justiciar helm in its packs); the Safeguard Shield (+1 to all saves) is Dammon's wares (DEN_Weaponsmith_Trade).
    Objective {
        optional: true,
        guided: true,
        needs: Some(&Done::Both(&EGG_SETTLED, &Done::Flag(DOCTOR_WAITS))),
        prefer: ZAITHISK_SAT.0,
        avoid: ZAITHISK_SAT.1,
        undo: &ZAITHISK_LOST,
        ..plain(ZAITHISK_SITTING, "CRE_Main_A", Goal::Use(ZAITHISK), Done::Flag(DOCTOR_SATISFIED))
    },
];

/// The infirmary's parasites, once nobody of the crèche is left to mind (objects/CRE_Main_A.txt:519, 149, 171: the single one on the office's table and the
/// pair in the ward). Before, its healer and guards never looked away: thirty-five seconds stood by the three of them for none, 2026-12-25.
pub(crate) const SPECIMENS: &[Objective] =
    &[jar("take the parasite of the infirmary's office", JARS[0]), jar("take the first parasite of the infirmary's ward", JARS[1]), jar("take the second parasite of the infirmary's ward", JARS[2])];

/// What Lady Esther is told (dialog CRE_Expeditioner), and what she is never told. A githyanki who meets her first is heard out before the egg can be named; told that her head is Lae'zel's,
/// she fought and died, and the egg's quest with her (2026-12-27: "My... eggs?" was taken for the handing over, and nothing barred the answer after it).
pub(in crate::play::story::walkthrough) const ESTHER_TOLD: (&[&str], &[&str]) = (
    &[
        "the egg right here",
        "the egg - here",
        "already have an egg",
        "have your egg",
        "i've got the githyanki egg",
        "not chasing you",
        "and why's that",
        "what's this 'good cause'",
        "explain your plight",
    ],
    &[
        "head is mine",
        "killing you",
        "revolting",
        "vile",
        "can't have the egg",
        "destroyed",
        "owlbear",
        "keep it",
        "not giving",
        "attack",
        "crush",
        "kick",
        "upfront",
        "up front",
        "not getting involved",
        "makes you think i'm friendly",
        "leave",
    ],
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::dialog::{choose, Answer};

    /// The answers offered, as the game shows them.
    fn offered(texts: &[&str]) -> Vec<Answer> {
        texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect()
    }

    /// The objective of the line named `name`.
    fn objective(name: &str) -> &'static Objective {
        LINE.iter().find(|o| o.name == name).expect("the objective")
    }

    #[test]
    fn lady_esther_is_heard_out_and_handed_the_egg() {
        use crate::play::dialog::{choose, Answer};
        let told = |texts: &[&'static str]| -> Option<&'static str> {
            let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: (*t).to_string() }).collect();
            choose(&offered, ESTHER_TOLD.0, ESTHER_TOLD.1).map(|i| texts[i])
        };
        // (What a githyanki is offered, 2026-12-27.)
        let greeted = ["Calm yourself, I am not chasing you.", "My... eggs?", "There's a crèche nearby? Direct me there at once.", "Leave."];
        assert_eq!(told(&greeted), Some(greeted[0]));
        let cause = ["You want to steal away our young? Your head is mine for daring to suggest it.", "And what's this 'good cause', exactly?", "I'm amazed you escaped the crèche alive, frankly."];
        assert_eq!(told(&cause), Some(cause[1]));
        let egg = "I already have an egg - here.";
        assert_eq!(told(&["You know, killing you is going to be very, very satisfying.", "I'm not getting involved in this.", egg]), Some(egg));
        assert_eq!(told(&["Why exactly do you want this egg?", "I have the egg right here. Take it."]), Some("I have the egg right here. Take it."));
    }

    #[test]
    fn the_healer_is_told_of_the_parasite_and_never_left_for_later() {
        let (prefer, avoid) = DOCTOR_HEARD;
        // (Her first greeting's questions, dialog CRE_GithInfirmary_Doctor 9837ec94.)
        let first = offered(&[
            "What does the <i>zaith'isk</i> do? ",
            "What are you hoping to learn from dissecting that thing?",
            "Is that thing's host still alive?",
            "I've got a tadpole needs removing. Can you help me?",
            "<i>Leave.</i>",
        ]);
        assert_eq!(choose(&first, prefer, avoid), Some(3));
        // (The second greeting's menu, 91607b45 -> 2f0c3071: the host's own line, among the questions about her machine and her dissection.)
        let second = offered(&[
            "What do you hope to gain from dissecting the <i>ghaik</i> spawn?",
            "Is your <i>zaith'isk</i> operational?",
            "Is that thing's host still alive?",
            "I have a tadpole of my own needs removing. Can you help with that?",
            "<i>Leave.</i>",
        ]);
        assert_eq!(choose(&second, prefer, avoid), Some(3));
        // (Her question of the host that leads to the plain "Unfortunately, yes.", where the menu has nothing plainer.)
        let alive = offered(&["What do you hope to gain from dissecting the <i>ghaik</i> spawn?", "Is that thing's host still alive?", "<i>Leave.</i>"]);
        assert_eq!(choose(&alive, prefer, avoid), Some(1));
        // (How long the host has been infected, d277d5d9: never the Deception that passes it off as a friend's.)
        let how_long = offered(&[
            "A few days? I stopped counting when I ran out of fingers.",
            "Longer than you'd expect ceremorphosis to take. And with none of the symptoms. ",
            "Too long. Just get this thing out of me.",
            "I'm not infected. I'm asking for a friend.",
        ]);
        assert_eq!(choose(&how_long, prefer, avoid), Some(2));
        // (Sent to the machine, 190c3563: the last answer has her fetch help.)
        let sent = offered(&["And the <i>zaith'isk</i> is? ", "What will the <i>zaith'isk</i> do?", "You have my thanks.", "Actually... Maybe I'll come back later."]);
        assert_eq!(choose(&sent, prefer, avoid), Some(2));
        let left = offered(&["And the <i>zaith'isk</i> is? ", "Actually... Maybe I'll come back later."]);
        assert_eq!(choose(&left, prefer, avoid), Some(0));
    }

    #[test]
    fn the_host_lies_down_and_makes_each_save_with_its_best_ability() {
        let (prefer, avoid) = ZAITHISK_SAT;
        let seat = offered(&["Will it hurt me?", "<i>Look to your companions for guidance.</i>", "<i>Lie down in the device. </i>", "<i>Step away.</i>"]);
        assert_eq!(choose(&seat, prefer, avoid), Some(2));
        let first = offered(&["<i>Follow the doctor's instruction. Seek the tadpole.</i>", "<i>Get out of the chair.</i>"]);
        assert_eq!(choose(&first, prefer, avoid), Some(0));
        let second = offered(&["<i>Stay calm. Guide the device closer.</i>", "<i>Enough is enough. Get out now.</i>"]);
        assert_eq!(choose(&second, prefer, avoid), Some(0));
        // (The third: a warlock's patron on Charisma before the Constitution anyone has; a barbarian's rage, with advantage.)
        let warlock = offered(&["<i>Keep going. Complete the extraction.</i>", "<i>Ask your patron to lend the tadpole some diabolic might.</i>", "<i>Free yourself. Escape.</i>"]);
        assert_eq!(choose(&warlock, prefer, avoid), Some(1));
        let barbarian = offered(&["<i>Keep going. Complete the extraction.</i>", "<i>LET THE TADPOLE FEED ON YOUR RAGE. MAKE IT <b>STRONG.</b></i>", "<i>Free yourself. Escape.</i>"]);
        assert_eq!(choose(&barbarian, prefer, avoid), Some(1));
        let rogue = offered(&["<i>Keep going. Complete the extraction.</i>", "<i>Free yourself. Escape.</i>"]);
        assert_eq!(choose(&rogue, prefer, avoid), Some(0));
        // (The healer's doubts: the lie, never the truth that sends her for her guards.)
        let doubts = offered(&[
            "The parasite lives, yes. And thank goodness - it saved me. ",
            "Your <i>zaith'isk </i>tried to kill me. And failed. ",
            "You're wrong. The parasite's dead. I felt it die. ",
            "<i>Pretend the zaith'isk wrecked your brain further - you don't know what she's talking about.</i>",
        ]);
        assert_eq!(choose(&doubts, prefer, avoid), Some(2));
        // (Lae'zel's moment: the host goes first.)
        let laezel = offered(&["Go ahead, Lae'zel. You've earned it.", "Stand back. I'm going first."]);
        assert_eq!(choose(&laezel, prefer, avoid), Some(1));
    }

    #[test]
    fn the_sitting_is_taken_back_when_it_costs_a_wit_or_brings_the_guards() {
        let sitting = objective(ZAITHISK_SITTING);
        assert!(sitting.guided && sitting.optional);
        for flag in ["DamageBrainINT", "DamageBrainWIS", "DamageBrainCON", "DoctorTriesToCallGuards", "DeviceExplodedWithDoctorInRoom"] {
            assert!(sitting.undo.iter().any(|f| f.contains(flag)), "{flag} is taken back");
        }
        assert_eq!(sitting.done, Done::Flag(DOCTOR_SATISFIED));
        // (Her talk comes first, and the machine waits for her to wait at it.)
        let talk = LINE.iter().position(|o| o.name == DOCTOR_TALK);
        assert!(talk.is_some_and(|t| LINE.iter().position(|o| o.name == ZAITHISK_SITTING) == Some(t + 1)));
        assert_eq!(objective(DOCTOR_TALK).undo, GUARDS_CALLED);
    }
}
