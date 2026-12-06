//! The game's state arrives as JSON and is read as `serde_json::Value`. `v["key"]` already gives `Value::Null` for a
//! missing key; these helpers read the rest without a pile of `as_*().unwrap_or(..)`.

use serde_json::Value;

/// The empty list `JsonExt::list` gives for anything that is not a list.
static EMPTY: Vec<Value> = Vec::new();

/// Lenient readers for `serde_json::Value`: a missing or mistyped field reads as a default, not an error.
pub trait JsonExt {
    /// A number (a float towards zero), a bool, or a string of digits; 0 for anything else.
    fn int(&self) -> i64;
    /// As [`JsonExt::int`], with `default` for null and anything that is not a number.
    fn int_or(&self, default: i64) -> i64;
    /// A number as a float; 0.0 for anything else.
    fn float(&self) -> f64;
    /// As [`JsonExt::float`], with `default` for null and anything that is not a number.
    fn float_or(&self, default: f64) -> f64;
    /// True only for `true` (and non-zero numbers).
    fn flag(&self) -> bool;
    /// The string, or "" for anything that is not one.
    fn s(&self) -> &str;
    /// The items of a list, none for anything else.
    fn list(&self) -> &[Value];
}

impl JsonExt for Value {
    fn int(&self) -> i64 {
        self.int_or(0)
    }

    fn int_or(&self, default: i64) -> i64 {
        match self {
            Value::Bool(b) => *b as i64,
            Value::Number(n) => n.as_i64().unwrap_or_else(|| n.as_f64().map(|x| x.trunc() as i64).unwrap_or(default)),
            Value::String(s) => s.trim().parse().unwrap_or(default),
            _ => default,
        }
    }

    fn float(&self) -> f64 {
        self.float_or(0.0)
    }

    fn float_or(&self, default: f64) -> f64 {
        match self {
            Value::Bool(b) => *b as i64 as f64,
            Value::Number(n) => n.as_f64().unwrap_or(default),
            Value::String(s) => s.trim().parse().unwrap_or(default),
            _ => default,
        }
    }

    fn flag(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
            _ => false,
        }
    }

    fn s(&self) -> &str {
        self.as_str().unwrap_or("")
    }

    fn list(&self) -> &[Value] {
        self.as_array().unwrap_or(&EMPTY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_what_the_bridge_sends() {
        let v = json!({"n": 3, "f": 2.7, "s": "12", "b": true, "l": ["a", 1, "b"], "z": 0});
        assert_eq!(v["n"].int(), 3);
        assert_eq!(v["f"].int(), 2);
        assert_eq!(v["s"].int(), 12);
        assert_eq!(v["missing"].int_or(-1), -1);
        assert!(v["b"].flag() && !v["z"].flag());
        assert_eq!(v["l"].list().len(), 3);
    }
}
