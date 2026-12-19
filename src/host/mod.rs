//! What touches the machine around the game: starting and stopping it ([`launch`]), one bot at a time ([`lock`]), its
//! graphics settings
//! ([`settings`]), its sound ([`audio`]), the battery ([`power`]), keeping the machine awake ([`awake`]), the bot as
//! a service of the user's session ([`service`]), Steam started before the game and kept beside it ([`launch::steam`]), and the [`supervisor`] that ties them to the player, with its watch
//! for the party standing idle (`idle`). What each system does its own way is in [`os`]: Linux (`linux/`) or macOS
//! (`mac/`).

pub mod audio;
pub mod framerate;
pub(crate) mod idle;
pub mod launch;
pub mod lock;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
pub mod os;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
pub mod os;
pub mod power;
pub mod service;
pub mod settings;
pub mod supervisor;

pub use os::awake;
