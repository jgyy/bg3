#![deny(warnings)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::missing_docs_in_private_items)]
//! A bot that plays Baldur's Gate 3, from a new game to the end credits.
//!
//! The game runs with a small library preloaded (`bridge/`) that reports what the bot can see and carries out simple
//! actions; every decision is made here, in Rust.
