//! Tests of the second act's answers.

use super::*;

#[test]
fn the_drider_is_talked_out_of_his_lantern() {
    use crate::play::dialog::{choose, Answer};
    let pick = |texts: &[&'static str]| {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, DRIDER_ANSWERS, DRIDER_AVOID).map(|i| texts[i])
    };
    // (The lines of SCL_Drider_PlayersAmbush, as a barbarian is offered them.)
    assert_eq!(pick(&["1. The Absolute protected me.", "2. Never mind me, how have you survived the curse?", "3. [BARBARIAN] ROAR.", "4. Attack the drider."]), Some("1. The Absolute protected me."));
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute guided me to you. She said I was to take yours.", "2. Lantern? Is that what protects you out here?", "3. Attack the drider."]),
        Some("2. Lantern? Is that what protects you out here?")
    );
    assert_eq!(
        pick(&[
            "1. [INTIMIDATION] That lantern is mine - by order of the Absolute. Drop it, or I'll boil your brain inside your skull.",
            "2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.",
            "3. Thank you - let's go.",
            "4. Or I could kill you and take that light.",
        ]),
        Some("2. [BARBARIAN] [INTIMIDATION] No - that lantern is mine, by order of the Absolute. Give it - now.")
    );
    assert_eq!(pick(&["1. Good. You may go now.", "2. So how does this work, exactly?", "3. Attack the drider."]), Some("1. Good. You may go now."));
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [BARBARIAN] [INTIMIDATION] GO. NOW.", "3. Attack the drider."]),
        Some("2. [BARBARIAN] [INTIMIDATION] GO. NOW.")
    );
    // (Anybody else's: the lines without a class.)
    assert_eq!(
        pick(&["1. [DECEPTION] The Absolute has blessed you. You will be safe.", "2. [INTIMIDATION] The Absolute wants you to go. Now!", "3. Attack the drider."]),
        Some("2. [INTIMIDATION] The Absolute wants you to go. Now!")
    );
}

#[test]
fn chop_is_talked_out_of_the_cage_key_and_the_cage_is_opened_before_the_chosen_door() {
    use crate::play::dialog::{choose, Answer};
    let pick = |texts: &[&'static str]| {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, colony::FREE_US.prefer, colony::FREE_US.avoid).map(|i| texts[i])
    };
    // (The lines of Chop's talk on bg3.wiki, as a wizard is offered them.)
    assert_eq!(
        pick(&[
            "1. [PERSUASION] I'll take the creature with me. It won't disrupt the hivemind anymore.",
            "2. [INTIMIDATION] Free the creature or I'll kill you and every one of your creations.",
            "3. Never mind."
        ]),
        Some("1. [PERSUASION] I'll take the creature with me. It won't disrupt the hivemind anymore.")
    );
    // (Both steps come before the hall's door, after Mizora, in the one level of the colony.)
    assert!(at(colony::FREE_MIZORA.name) < at(colony::FREE_US.name));
    assert!(at(colony::FREE_US.name) < at("go in to where Ketheric stands with the chosen"), "Us is freed before the door's scene kills it");
}

/// Where a step stands in the main line.
fn at(name: &str) -> usize {
    MAIN_LINE.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name} is of the line"))
}

/// Every global flag a condition reads.
fn flags<'a>(done: &'a Done, out: &mut Vec<&'a str>) {
    match done {
        Done::Flag(f) | Done::Unset(f) => out.push(f),
        Done::Either(a, b) | Done::Both(a, b) => {
            flags(a, out);
            flags(b, out);
        }
        _ => {}
    }
}

/// Whether a name ends in a game GUID, as the story's flags and objects do.
fn shaped(name: &str) -> bool {
    name.len() > 36 && name.as_bytes()[name.len() - 37] == b'_' && name[name.len() - 36..].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[test]
fn the_flags_guards_and_undos_of_the_new_steps_are_the_games_names() {
    let own = [side::ZEVLOR_POD, side::ZEVLOR_TALK];
    for o in side::LINE.iter().chain(prison::LINE).chain(moonrise::AFTER).chain(descent::LAB).chain(side::FORGE).chain(own.iter()) {
        let mut seen = Vec::new();
        flags(&o.done, &mut seen);
        if let Some(need) = o.needs {
            flags(need, &mut seen);
        }
        seen.extend(o.undo);
        assert!(seen.iter().all(|f| shaped(f)), "{}: {seen:?}", o.name);
        assert!(o.guard.iter().all(|g| shaped(g) || *g == crate::play::story::HOST), "{}: {:?}", o.name, o.guard);
    }
}

#[test]
fn the_towns_errands_are_done_in_one_pass_before_the_journey_for_the_prisons_level() {
    let farm = at(FARM_TRIP);
    let first = at("send Arabella to camp and promise to find her parents");
    assert!(at("take the drider's moonlantern and free its pixie") < first);
    for o in side::LINE {
        assert!(at(o.name) < farm, "{} comes before the journey", o.name);
        assert!(o.optional, "{} is a side matter", o.name);
    }
    // (The House of Healing: the nurse's wares while it is at peace, then the body, then the surgeon, then the lute.)
    let order = [
        "buy from the House of Healing's nurse",
        "find Arabella's parents in the House of Healing",
        "fight Malus Thorm in the House of Healing",
        "take Art Cullagh's lute from the House of Healing",
        "open the Masons' Guild's hidden wall",
        "read the masons' log in their hidden cellar",
        "wake Art Cullagh with his lute",
        "bring Halsin to Art Cullagh",
        "save Rolan from the shadows on the battlefield",
    ];
    assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{order:?}");
    assert!(at("bring Halsin to Art Cullagh") < at(MOONRISE_VISIT[0]));
    // (Where the town is cursed, the errands wait on the pixie's ward: the town's steps carry it.)
    for name in ["find Arabella's parents in the House of Healing", "fight Malus Thorm in the House of Healing", "open the Masons' Guild's hidden wall", "open the door under the Ketheric statue"] {
        let o = &MAIN_LINE[at(name)];
        let mut seen = Vec::new();
        flags(o.needs.expect("a gate"), &mut seen);
        assert!(seen.contains(&PIXIE_WARD), "{name}");
    }
}

#[test]
fn the_prison_is_cleared_and_opened_and_waited_out_before_minthara_is_walked_out() {
    let (journey, farm) = (at(MOONRISE_VISIT[1]), at(FARM_TRIP));
    assert!(journey < at("buy from Moonrise's traders") && at("buy from Moonrise's traders") < farm);
    // (Her steps keep their order, and the jailbreak lies between her freeing and her walk out: she follows through it.)
    let steps: Vec<usize> = MOONRISE_VISIT.iter().map(|name| at(name)).collect();
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]), "{steps:?}");
    assert!(farm < steps[2]);
    let (from, to) = (steps[3], steps[4]);
    let waits = at("see the prisoners out of Moonrise's prison");
    let in_between: Vec<&Objective> = MAIN_LINE[from + 1..to].iter().collect();
    assert_eq!(in_between.len(), 19, "the docks' guards, the way back down, the prison's guards, the talks, the cells and the waits at the docks lie between");
    assert!(at("go back down to Moonrise's prison for its captives") < at("strike down the prison's first guard"), "down before the guards");
    for name in ["strike down the prison's second guard", "find the tieflings in Moonrise's prison", "open the gnomes' cell", "open the tieflings' cell"] {
        assert!(from < at(name) && at(name) < waits, "{name}");
    }
    // (The guards go before a prisoner is spoken to or a cell opened, which they would see.)
    let strikes: Vec<usize> = in_between.iter().filter(|o| o.name.starts_with("strike down")).map(|o| at(o.name)).collect();
    assert_eq!(strikes.len(), 11);
    assert!(strikes.iter().all(|s| *s < at("find the tieflings in Moonrise's prison")));
    assert!(at("find Wulbren in Moonrise's prison") < at("open the gnomes' cell"));
    // (Once begun, the jailbreak is over before anyone leaves: no map, no camp, no night's rest, no rest before a fight, anywhere in between.)
    // (But for the way back down, which is made by the map from wherever the party stands.)
    for o in in_between.iter().filter(|o| !o.name.starts_with("go back down")) {
        assert!(o.stays && o.sleepless && !o.rested, "{} keeps the party in the prison", o.name);
    }
    assert!(!MAIN_LINE[waits].optional, "the wait is no side matter, given up after a minute");
    // (The thanks come after: the freed are sent to the inn as the jailbreak ends.)
    for name in ["take Barcus's thanks at the Last Light Inn", "hear Alfira's thanks with her tieflings back", "hear Bex's thanks with Danis back"] {
        assert!(to < at(name) && at(name) < at("enter the Thorm mausoleum"), "{name}");
    }
    assert!(at("hear Bex's thanks with Danis back") < at("step into the pool to the Shadowfell"));
}

#[test]
fn zevlors_pod_is_opened_in_the_colony_between_mizora_and_the_lift() {
    assert!(at("free Mizora from her pod for Wyll") < at("release the colony's pods for Zevlor"));
    assert!(at("release the colony's pods for Zevlor") < at("talk to Zevlor after the pod fight"));
    assert!(at("talk to Zevlor after the pod fight") < at("ride the colony's lift down"));
    assert!(MAIN_LINE[at("release the colony's pods for Zevlor")].avoid.contains(&"purge"));
}

#[test]
fn the_second_acts_quests_name_steps_of_the_line() {
    for quest in QUESTS {
        assert!(!quest.by.is_empty(), "{}", quest.title);
        for name in quest.by {
            assert!(at(name) < at(quest.before), "{}: {name}", quest.title);
        }
    }
}

#[test]
fn balthazars_rooms_the_hidden_wall_and_the_towers_beasts_are_gone_over_between_the_roof_and_the_jump() {
    let order = [
        "fight Ketheric on the roof of Moonrise",
        "open the door to Balthazar's rooms",
        "open the inner door of Balthazar's rooms",
        "pull the safe book on Balthazar's shelf",
        "take the heart from Balthazar's rooms",
        "set the heart on Balthazar's altar",
        "read Balthazar's secret book behind the bookcase",
        "erase the sigils of Balthazar's ritual circle",
        "go to the spot the Masons' map marks in Moonrise's cellar",
        "break the hidden wall in Moonrise's cellar",
        "clear Moonrise Towers of what is left",
        "grow to level 8 before the colony",
        "jump down after Ketheric into the colony",
    ];
    assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{order:?}");
    // (The map is taken in the town long before: its cellar is what the wall waits on.)
    assert!(at("take the Masons' treasure map") < at("fight Ketheric on the roof of Moonrise"));
    assert!(at("read the masons' log in their hidden cellar") < at("take the Masons' treasure map"));
    for o in moonrise::AFTER {
        assert!(o.optional, "{} is a side matter", o.name);
    }
    // (Never the trapped books: the safe one only, and the circle's answers never craft the lantern.)
    assert!(MAIN_LINE.iter().all(|o| !matches!(o.goal, Goal::Use(item) | Goal::UseOnce(item) if item.contains("TrapBook_002") || item.contains("TrapBook_003") || item.contains("TrapBook_004"))));
    let circle = &MAIN_LINE[at("erase the sigils of Balthazar's ritual circle")];
    assert!(circle.avoid.contains(&"craft") && circle.avoid.contains(&"lantern") && circle.prefer.contains(&"destroy this foul thing"));
    // (The towers' hunt is the one kept to the towers: within reach of the roof's door.)
    let hunt = &MAIN_LINE[at("clear Moonrise Towers of what is left")];
    assert!(matches!(hunt.ground, Ground::Lair(door, reach) if door == ROOF_DOOR && reach < 200.0));
    assert!(matches!(hunt.goal, Goal::Hunt));
}

#[test]
fn the_colonys_top_level_is_gone_over_between_the_pods_and_the_lift_down() {
    let order = [
        "talk to Zevlor after the pod fight",
        "fight Kressa the Mistress of Souls in the barracks",
        "clear the colony's top level of what is left",
        "take Mol's eyepatch from the necromancer's laboratory",
        "begin the vault's puzzle at its console",
        "join the vault's first chain of nodes",
        "join the vault's second chain of nodes",
        "join the vault's third chain of nodes",
        "join the vault's fourth chain of nodes",
        "take the memory jar from the colony's vault",
        "ride the colony's lift down",
    ];
    assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{order:?}");
    for o in descent::LAB {
        assert!(o.optional, "{} is a side matter", o.name);
        // (Never gone back to once the hall of the three chosen is entered or Ketheric has fallen: it escapes by those flags.)
        let mut seen = Vec::new();
        flags(&o.done, &mut seen);
        assert!(seen.contains(&SHOWDOWN_BEGUN) && seen.contains(&KETHERIC_DEAD), "{} ends with the hall", o.name);
    }
    // (Kressa: only "Attack." answers the high alert, and only a party of the eighth level goes in, rested.)
    let kressa = &MAIN_LINE[at("fight Kressa the Mistress of Souls in the barracks")];
    assert!(kressa.rested && kressa.prefer == ["attack"] && kressa.avoid.contains(&"blessing"));
    assert!(matches!(kressa.needs, Some(Done::PartyLevel(8))));
    // (The colony's hunt stays on the top level: its centre is the restoration station the party is healed at.)
    assert!(matches!(MAIN_LINE[at("clear the colony's top level of what is left")].ground, Ground::Lair(station, _) if station.starts_with("S_COL_RegenStation_")));
    // (The vault: 23 nodes, no node in two chains, all the game's names, each chain done by its own locked node's flag.)
    let mut nodes: Vec<&str> = Vec::new();
    for chain in ["join the vault's first chain of nodes", "join the vault's second chain of nodes", "join the vault's third chain of nodes", "join the vault's fourth chain of nodes"] {
        let Goal::UseEach(items) = MAIN_LINE[at(chain)].goal else { panic!("{chain} uses nodes one after the other") };
        assert!(items.iter().all(|n| shaped(n) && n.starts_with("S_COL_VaultPuzzle_3_")), "{chain}");
        nodes.extend(items);
    }
    assert_eq!(nodes.len(), 23);
    nodes.sort_unstable();
    nodes.dedup();
    assert_eq!(nodes.len(), 23, "no node is in two chains");
}

#[test]
fn karlachs_engine_is_mended_at_last_light_after_the_recruits_with_iron_in_hand() {
    assert!(at("take the orthon's gem") < at("take the orthon's infernal plate"));
    assert!(at("take the orthon's infernal plate") < at("ride the disc down the Gauntlet's shaft"));
    assert!(at("take the infernal iron at the ruined Masonry") < at("save Rolan from the shadows on the battlefield"));
    let order = ["recruit Minthara", "have Dammon mend Karlach's engine at Last Light", "sleep until Karlach's engine can be mended further", "have Dammon finish Karlach's engine at Last Light"];
    assert!(order.windows(2).all(|pair| at(pair[0]) < at(pair[1])), "{order:?}");
    assert!(at("have Dammon finish Karlach's engine at Last Light") < at("take the road to Baldur's Gate"));
    for o in side::FORGE {
        assert!(o.optional && o.needs.is_some(), "{} is a side matter, asked for only where it can come about", o.name);
    }
    for name in ["have Dammon mend Karlach's engine at Last Light", "have Dammon finish Karlach's engine at Last Light"] {
        assert_eq!(MAIN_LINE[at(name)].with, [KARLACH], "{name} is an origin moment of Karlach's");
    }
}

#[test]
fn the_harper_scouts_are_helped_on_the_road_after_the_battlefield() {
    assert!(at("send Rolan back to the Last Light Inn") < at("help the Harper scouts against the shadows"));
    assert!(at("help the Harper scouts against the shadows") < at("hear the Harper scouts after the fight"));
    assert!(at("hear the Harper scouts after the fight") < at(MOONRISE_VISIT[0]));
    let help = &MAIN_LINE[at("help the Harper scouts against the shadows")];
    assert_eq!(help.guard.len(), 4, "all four scouts are kept alive: one fallen turns the rest on the party for good");
}

#[test]
fn the_drider_is_cowed_by_a_sorcerer_and_the_convoy_not_joined() {
    use crate::play::dialog::{choose, Answer};
    let pick = |texts: &[&'static str]| {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, DRIDER_ANSWERS, DRIDER_AVOID).map(|i| texts[i])
    };
    // (As the Dark Urge was offered them, 2026-12-23.)
    let threat = "1. [SORCERER] [INTIMIDATION] That lantern is mine - by order of the Absolute. Drop it, or I'll boil your brain inside your skull.";
    assert_eq!(pick(&[threat, "3. Or I could kill you and take that light.", "2. Thank you - let's go."]), Some(threat));
    let sent_off = "[INTIMIDATION] The Absolute wants you to go. Now!";
    assert_eq!(pick(&["[SORCERER] [DECEPTION] (Wave hands.) There - you now carry the blessing of the Absolute. You'll be safe.", sent_off, "Attack the drider."]), Some(sent_off));
    for name in ["meet the drider's convoy on the road", "talk the drider out of his lantern"] {
        assert!(MAIN_LINE[at(name)].undo.contains(&CONVOY_JOINED), "{name}: joined, it is taken back");
    }
}

#[test]
fn the_pixie_is_let_out_and_never_crushed() {
    use crate::play::dialog::{choose, Answer};
    let pick = |texts: &[&'static str]| {
        let offered: Vec<Answer> = texts.iter().enumerate().map(|(i, t)| Answer { id: i as i64, text: t.to_string() }).collect();
        choose(&offered, PIXIE_ANSWERS, PIXIE_AVOID).map(|i| texts[i])
    };
    // (As the Dark Urge was offered them, 2026-12-23.)
    assert_eq!(
        pick(&["5. Release the pixie.", "1. Who are you?", "2. You're fuel for the lantern? How does that work?", "6. Ignore the pixie. You'll be needing this lamp."]),
        Some("5. Release the pixie.")
    );
    let ask = "2. Refuse to crush her. Ask her for help against the shadow curse.";
    let kill = "1. A beautiful thing it would be, to end a life in this first moment of freedom.";
    assert_eq!(pick(&[kill, ask, "3. What's on offer?", "4. Nothing - my help doesn't come with strings attached."]), Some(ask));
    assert_ne!(pick(&[kill, "3. What's on offer?"]), Some(kill));
    let taken = MAIN_LINE.iter().filter(|o| o.prefer == PIXIE_ANSWERS);
    assert!(taken.clone().count() == 3 && taken.clone().all(|o| o.undo == PIXIE_DEAD), "a pixie killed is taken back");
}
