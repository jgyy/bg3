//! What a character's rests give it, by the engine's own count: known of the macOS build alone (its conventions were read from that executable), so here nothing is told and nothing spent.

use serde::Deserialize;
use serde_json::{json, Value};

/// One resource of one character asked about.
#[derive(Debug, Clone, Deserialize)]
pub struct Ask {}

/// Why nothing is told.
const UNKNOWN: &str = "this build of the game is not the one its resources are known of";

/// Whether the engine's functions are at hand: never.
pub fn ready() -> Result<(), String> {
    Err(UNKNOWN.into())
}

/// Refuses each of `asks`.
pub fn run(asks: &[Ask]) -> Vec<Value> {
    asks.iter().map(|_| json!({ "error": UNKNOWN })).collect()
}
