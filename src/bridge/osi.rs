//! The Osiris built-ins the bot uses, typed.
//!
//! Each is one request to the bridge (`POST /osi`). Characters and objects are named by their GUID string, with or
//! without the name in front (`S_Player_Gale_ad9af97d-...` or `ad9af97d-...`). Positions are `[x, y, z]` with `y`
//! up: `x` and `z` are the map's coordinates.

use serde_json::{json, Value};

use super::{Bridge, BridgeError};

/// A position in the world: x, height, z.
pub type Pos = [f64; 3];

/// The flat distance between two positions (ignoring height).
pub fn flat_distance(a: Pos, b: Pos) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The GUID part of an object's name (`S_Player_Gale_ad9...` is `ad9...`): the last 36 characters.
pub fn guid(name: &str) -> &str {
    if name.len() >= 36 {
        &name[name.len() - 36..]
    } else {
        name
    }
}

/// Whether two object names are the same object.
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && guid(a) == guid(b)
}

/// Value `i` of a query's answer as a float.
fn f(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(Value::as_f64).unwrap_or(0.0)
}

/// Value `i` of a query's answer as an integer.
fn n(args: &[Value], i: usize) -> i64 {
    args.get(i).and_then(Value::as_i64).unwrap_or(0)
}

/// Value `i` of a query's answer as a string.
fn s(args: &[Value], i: usize) -> String {
    args.get(i).and_then(Value::as_str).unwrap_or("").to_string()
}

impl Bridge {
    /// The character the player controls (the host's), as a GUID.
    pub fn host_character(&self) -> Result<Option<String>, BridgeError> {
        Ok(self.query("GetHostCharacter", &[Value::Null])?.map(|a| s(&a, 0)).filter(|g| !g.is_empty()))
    }

    /// Where an object is.
    pub fn position(&self, obj: &str) -> Result<Option<Pos>, BridgeError> {
        Ok(self.query("GetPosition", &[json!(obj), Value::Null, Value::Null, Value::Null])?.map(|a| [f(&a, 1), f(&a, 2), f(&a, 3)]))
    }

    /// An object's hit points.
    pub fn hitpoints(&self, obj: &str) -> Result<Option<i64>, BridgeError> {
        Ok(self.query("GetHitpoints", &[json!(obj), Value::Null])?.map(|a| n(&a, 1)))
    }

    /// An object's maximum hit points.
    pub fn max_hitpoints(&self, obj: &str) -> Result<Option<i64>, BridgeError> {
        Ok(self.query("GetMaxHitpoints", &[json!(obj), Value::Null])?.map(|a| n(&a, 1)))
    }

    /// The level (region) an object is in (`TUT_Avernus_C`, `WLD_Main_A` ...).
    pub fn region(&self, obj: &str) -> Result<Option<String>, BridgeError> {
        Ok(self.query("GetRegion", &[json!(obj), Value::Null])?.map(|a| s(&a, 1)).filter(|r| !r.is_empty()))
    }

    /// A yes/no query of one object (`IsDead`, `IsInCombat` ...).
    pub fn is(&self, query: &str, obj: &str) -> Result<bool, BridgeError> {
        Ok(self.query(query, &[json!(obj), Value::Null])?.is_some_and(|a| n(&a, 1) != 0))
    }

    /// Sends a character walking (or running: `speed` is `Walk`, `Run` or `Sprint`) to a position; the engine fires
    /// `EntityEvent(character, event)` on arrival.
    pub fn move_to(&self, character: &str, to: Pos, speed: &str, event: &str) -> Result<bool, BridgeError> {
        self.call("CharacterMoveToPosition", &[json!(character), json!(to[0]), json!(to[1]), json!(to[2]), json!(speed), json!(event), json!(0)])
    }

    /// Sends a character to another object (to `target`'s position); `EntityEvent(character, event)` on arrival.
    pub fn move_to_object(&self, character: &str, target: &str, speed: &str, event: &str) -> Result<bool, BridgeError> {
        self.call("CharacterMoveTo", &[json!(character), json!(target), json!(speed), json!(event), json!(0)])
    }

    /// Whether a story flag is set (`obj` is the flag's owner; NULL GUID for global flags).
    pub fn flag(&self, flag: &str, obj: &str) -> Result<bool, BridgeError> {
        Ok(self.query("GetFlag", &[json!(flag), json!(obj), Value::Null])?.is_some_and(|a| n(&a, 2) != 0))
    }

    /// Whether a quest's step is unlocked for a character.
    pub fn quest_step(&self, character: &str, quest: &str, step: &str) -> Result<bool, BridgeError> {
        Ok(self.query("QuestUpdateIsUnlocked", &[json!(character), json!(quest), json!(step), Value::Null])?.is_some_and(|a| n(&a, 3) != 0))
    }

    /// Ends the active character's turn in combat.
    pub fn end_turn(&self, character: &str) -> Result<bool, BridgeError> {
        self.call("EndTurn", &[json!(character)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_and_distances() {
        let a = "S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604";
        assert_eq!(guid(a), "ad9af97d-75da-406a-ae13-7071c563f604");
        assert!(same(a, "ad9af97d-75da-406a-ae13-7071c563f604"));
        assert!(!same("", ""));
        assert_eq!(flat_distance([0.0, 5.0, 0.0], [3.0, -2.0, 4.0]), 5.0);
    }
}
