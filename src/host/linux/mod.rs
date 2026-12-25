//! The host on Linux: the game preloaded with the bridge and kept off the discrete GPU ([`game`]), systemd for the
//! bot's service ([`manager`]), and logind's and the desktop's locks against sleep ([`awake`]).

pub mod awake;
pub mod game;
#[path = "systemd.rs"]
pub mod manager;
pub mod process;
