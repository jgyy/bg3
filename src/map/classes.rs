//! How hard the game makes a lock to pick and a trap to disarm: the difficulty classes a level's objects name (`LockDifficultyClassID`,
//! `DisarmDifficultyClassID`), as the game's own `DifficultyClasses` list them. The dice are rolled against what the lock itself asks, as they are for a
//! player who clicks on it: every one was once rolled at its act's medium class, and the Counting House's great door, which no tool opens, gave way at a
//! 15 (2026-12-25).

use super::LevelMap;
use crate::bridge::osi::{guid, same};

/// From this on no tool does it: the game shows "impossible" where it would show the number.
const BEYOND: i64 = 99;

/// A difficulty class of the game's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class {
    /// its name
    name: &'static str,
    /// its GUID
    guid: &'static str,
    /// what the roll has to come to
    pub dc: i64,
}

impl Class {
    /// The name the story's built-ins take.
    pub fn id(&self) -> String {
        format!("{}_{}", self.name, self.guid)
    }

    /// Whether no tool does it, however the dice fall.
    pub fn beyond(&self) -> bool {
        self.dc >= BEYOND
    }
}

/// The classes the levels' locks and traps name.
const CLASSES: [Class; 29] = [
    Class { name: "Act1_Zero", guid: "4dfcb0ff-e02a-4efd-b132-77dfd956055e", dc: 0 },
    Class { name: "Act1_Negligible", guid: "2728289e-841d-4273-a29a-f24ae9f8c4fb", dc: 2 },
    Class { name: "Act1_VeryEasy", guid: "8d398021-34e0-40b9-b7b2-0445f38a4c0b", dc: 5 },
    Class { name: "Act1_Easy", guid: "31e92da6-bac9-46f7-af99-5f33d98fd4f0", dc: 7 },
    Class { name: "Act1_Medium", guid: "fa621d38-6f83-4e42-a55c-6aa651a75d46", dc: 10 },
    Class { name: "Act1_Challenging", guid: "5e7ff0e9-6c80-459c-a636-3a3e8417a61a", dc: 12 },
    Class { name: "Act1_Hard", guid: "831e1fbe-428d-4f4d-bd17-4206d6efea35", dc: 15 },
    Class { name: "Act1_VeryHard", guid: "8986db4d-09af-46ee-9781-ac88ec10fa0e", dc: 18 },
    Class { name: "Act1_NearlyImpossible", guid: "ea049218-36a8-4440-a3fc-f3019a57c86b", dc: 20 },
    Class { name: "Act1_Impossible", guid: "63c8b98d-25dc-455a-84e3-c84d0c12263b", dc: 25 },
    Class { name: "Act2_VeryEasy", guid: "9d1f2171-fef1-4c03-9e83-523485174c46", dc: 6 },
    Class { name: "Act2_Easy", guid: "0d9484eb-f680-4a33-853d-46fda64883f2", dc: 10 },
    Class { name: "Act2_Medium", guid: "89f0acd4-346f-479d-8b7a-1a3eb5382f6d", dc: 14 },
    Class { name: "Act2_Challenging", guid: "c44bfd7d-84de-4568-9c57-a059b8df5435", dc: 16 },
    Class { name: "Act2_Hard", guid: "91fb3598-dd68-4fa8-a306-2c7284709b08", dc: 18 },
    Class { name: "Act2_VeryHard", guid: "f3aa825b-785e-4f4a-90af-565c7e943609", dc: 21 },
    Class { name: "Act2_ExtraHard", guid: "753ed8df-b5dc-4584-b9fa-de18c4c956b2", dc: 24 },
    Class { name: "Act2_NearlyImpossible", guid: "52918812-bc1c-43b5-881a-58443902f5fa", dc: 30 },
    Class { name: "Act3_VeryEasy", guid: "b9cea18d-f40a-444d-a692-76582a69130c", dc: 7 },
    Class { name: "Act3_Easy", guid: "5028066b-6ea0-4a6a-9e3e-53bee62559a7", dc: 10 },
    Class { name: "Act3_Medium", guid: "77cee1c4-384a-4217-b670-67db3c7add57", dc: 15 },
    Class { name: "Act3_Challenging", guid: "96bc76f2-0b2e-4a79-854f-e4971a772c36", dc: 18 },
    Class { name: "Act3_Hard", guid: "6298329e-255c-4826-9209-e911873b64e7", dc: 20 },
    Class { name: "Act3_VeryHard", guid: "60916b01-ba4c-418e-9f30-19a669704b4d", dc: 25 },
    Class { name: "Act3_NearlyImpossible", guid: "7bf230a0-b68a-4c79-a785-79b498d6c36b", dc: 30 },
    Class { name: "Act3_Impossible", guid: "ef0d0c54-3500-466f-98db-5c0600158cb7", dc: 99 },
    Class { name: "Legacy_10", guid: "625be976-7a67-4394-97c8-14c69715ae4b", dc: 10 },
    Class { name: "Legacy_14", guid: "598ee99a-f9e9-4a07-a98a-d1379131daa1", dc: 14 },
    Class { name: "Legacy_15", guid: "bddbb9b8-a242-4c3e-a2eb-3fd274c0c539", dc: 15 },
];

/// What an object says that is a trap to the game and is not to be disarmed (a plate of a riddle, a glyph).
const NOT_AT_ALL: Class = Class { name: "", guid: "00000000-0000-0000-0000-000000000000", dc: BEYOND };

/// How hard a trap is that says nothing itself, by a part of its template's name (the templates' own classes; those of all the others say [`TRAP`]).
const BY_TEMPLATE: [(&str, &str); 10] = [
    ("Gaspit_Cave", "Act2_NearlyImpossible"),
    ("ZhentDungeon_ProximityExplosive", "Act1_Hard"),
    ("SharTemple_Beacon", "Act1_Hard"),
    ("IronThrone_HeatDetector", "Act3_VeryEasy"),
    ("Gortash_ControlPanel", "Legacy_15"),
    ("Fireworks_Rocket", "Act3_Easy"),
    ("SewersDiggingChest", "Act3_Medium"),
    ("CountingHouse_AlarmTrigger", "Act3_Medium"),
    ("Glyph", ""),
    ("NonTrap", ""),
];
/// The class of most traps' templates.
const TRAP: &str = "Act1_Medium";

/// The class called `name` (none: what is not to be done at all).
fn called(name: &str) -> Class {
    CLASSES.iter().find(|class| class.name == name).copied().unwrap_or(NOT_AT_ALL)
}

/// The class a level's file names by the sixteen bytes of its GUID, None where it is none of [`CLASSES`]'.
pub(super) fn read(bytes: &[u8]) -> Option<Class> {
    let [a, b, c, d, e, f, g, h, rest @ ..] = bytes.first_chunk::<16>()?;
    // (Three numbers, the lowest byte first, and eight bytes changed about by twos.)
    let mut text = format!("{d:02x}{c:02x}{b:02x}{a:02x}-{f:02x}{e:02x}-{h:02x}{g:02x}-");
    for (i, _) in rest.iter().enumerate() {
        if i == 2 {
            text.push('-');
        }
        text.push_str(&format!("{:02x}", rest[i ^ 1]));
    }
    CLASSES.iter().chain([&NOT_AT_ALL]).find(|class| class.guid == text).copied()
}

/// How hard the lock of `what` is on `level`, whose map is `map`: as it says itself, and where it says nothing as the act's hard ones are.
pub fn of_lock(map: Option<&LevelMap>, level: Option<&str>, what: &str) -> Class {
    let own = map.and_then(|map| map.objects.iter().find(|o| same(&o.guid, guid(what)))).and_then(|o| o.lock).filter(|class| *class != NOT_AT_ALL);
    own.unwrap_or_else(|| {
        called(match level.unwrap_or_default().split('_').next().unwrap_or_default() {
            "WLD" | "CRE" | "Cre" | "TUT" => "Act1_Hard",
            "SCL" => "Act2_Hard",
            _ => "Act3_Hard",
        })
    })
}

/// How hard the trap `what`, made from `template`, is to disarm on the level of `map`: as it says itself, and else as its template does.
pub fn of_trap(map: Option<&LevelMap>, what: &str, template: &str) -> Class {
    let own = map.and_then(|map| map.objects.iter().find(|o| same(&o.guid, guid(what)))).and_then(|o| o.trap);
    own.unwrap_or_else(|| called(BY_TEMPLATE.iter().find(|(part, _)| template.contains(part)).map_or(TRAP, |(_, class)| class)))
}

#[cfg(test)]
mod tests {
    use super::super::objects::Object;
    use super::*;

    /// A level with one object: its lock's class and its trap's.
    fn level(lock: Option<Class>, trap: Option<Class>) -> LevelMap {
        let guid = "97933ead-8014-4241-8d83-477e658d9000".to_string();
        LevelMap { objects: vec![Object { name: "S_Door".into(), guid, lock, trap, ..Object::default() }], ..LevelMap::default() }
    }

    #[test]
    fn a_lock_is_as_hard_as_it_says_itself() {
        let door = "S_Door_97933ead-8014-4241-8d83-477e658d9000";
        let vault = level(Some(called("Act3_Impossible")), None);
        assert!(of_lock(Some(&vault), Some("CTY_Main_A"), door).beyond(), "the Counting House's great door");
        assert_eq!(of_lock(Some(&level(Some(called("Act1_VeryEasy")), None)), Some("WLD_Main_A"), door).dc, 5);
        let unsaid = level(None, None);
        assert_eq!([Some("WLD_Main_A"), Some("SCL_Main_A"), Some("CTY_Main_A"), None].map(|at| of_lock(Some(&unsaid), at, door).dc), [15, 18, 20, 20], "one that says nothing is no easy one");
        assert_eq!(of_lock(None, Some("CTY_Main_A"), door).id(), "Act3_Hard_6298329e-255c-4826-9209-e911873b64e7");
    }

    #[test]
    fn a_trap_is_as_hard_as_it_or_its_template_says() {
        let trap = "S_Door_97933ead-8014-4241-8d83-477e658d9000";
        assert_eq!(of_trap(Some(&level(None, Some(called("Act3_VeryHard")))), trap, "PUZ_GEN_Trap_Gaspit_Temple_A").dc, 25);
        assert_eq!(of_trap(None, trap, "PUZ_GEN_Trap_Gaspit_Temple_A").dc, 10);
        assert_eq!(of_trap(None, trap, "PUZ_GEN_Trap_Gaspit_Cave_A_Moss_A_Hag").dc, 30);
        assert!(of_trap(None, trap, "PUZ_Trap_TeleportGlyph").beyond() && of_trap(Some(&level(None, Some(NOT_AT_ALL))), trap, "").beyond());
    }

    #[test]
    fn a_class_is_read_from_the_file_s_bytes() {
        // (Act3_Medium_77cee1c4-384a-4217-b670-67db3c7add57)
        let bytes = [0xc4, 0xe1, 0xce, 0x77, 0x4a, 0x38, 0x17, 0x42, 0x70, 0xb6, 0xdb, 0x67, 0x7a, 0x3c, 0x57, 0xdd];
        assert_eq!(read(&bytes).map(|class| class.dc), Some(15));
        assert_eq!(read(&[0; 16]), Some(NOT_AT_ALL));
        assert_eq!(read(&[1; 16]), None);
        assert_eq!(read(&bytes[..8]), None);
    }

    #[test]
    fn every_template_s_class_is_one_of_the_game_s() {
        for (_, class) in BY_TEMPLATE.iter().filter(|(_, class)| !class.is_empty()) {
            assert!(CLASSES.iter().any(|known| known.name == *class), "{class}");
        }
    }
}
