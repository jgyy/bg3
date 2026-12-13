//! The host on macOS: the game inside its application bundle with the bridge inserted ([`game`]), its processes
//! found without a `/proc` ([`process`]), launchd for the bot's service ([`manager`]), and `caffeinate` against
//! sleep ([`awake`]).

pub mod awake;
pub mod game;
#[path = "launchd.rs"]
pub mod manager;
pub mod process;
