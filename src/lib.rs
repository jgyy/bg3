#![deny(warnings)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::missing_docs_in_private_items)]
//! A bot that plays Baldur's Gate 3, from a new game to the end credits.
//!
//! The game runs with a small library preloaded (`bridge/`): it reports what the bot can see (the story's events, the
//! UI's elements, the story engine's queries) and carries out simple actions (the story engine's calls, clicks on the
//! UI, key presses). Every decision is made here, in Rust:
//!
//! - `bridge` talks to the game: the HTTP client, the UI tree, typed Osiris built-ins,
//! - `play` plays: menus, dialogs, combat turns, and the walkthrough of the story,
//! - `host` keeps the game going: starting it on the integrated GPU, its settings and sound, the battery, crashes,
//! - `map` reads the game's own files for what a player sees on the map: a level's ground, its doors and ladders.

pub(crate) mod base;
pub(crate) mod logging;

pub(crate) mod bridge;
pub(crate) mod campaigns;
pub mod cli;
pub(crate) mod host;
pub(crate) mod map;
pub(crate) mod play;
pub(crate) mod rules;
