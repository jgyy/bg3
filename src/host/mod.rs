//! What touches the machine around the game: starting and stopping it ([`launch`]), its graphics settings
//! ([`settings`]), its sound ([`audio`]), the battery ([`power`]), keeping the machine awake ([`awake`]), the systemd
//! service ([`service`]), and the [`supervisor`] that ties them to the player.

pub mod audio;
pub mod awake;
pub mod launch;
pub mod power;
pub mod service;
pub mod settings;
pub mod supervisor;
