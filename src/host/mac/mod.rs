//! The host on macOS: the game inside its application bundle with the bridge inserted ([`game`]), its processes
//! found without a `/proc` ([`process`]), launchd for the bot's service ([`manager`]), and `caffeinate` against
//! sleep ([`awake`]), the system's Game Mode kept off ([`game_mode`]); the bot's program carries a certificate of its own, so that the system's questions about
//! what it may read are answered once ([`signing`]).

pub mod awake;
pub mod game;
pub mod game_mode;
#[path = "launchd.rs"]
pub mod manager;
pub mod process;
pub mod signing;
