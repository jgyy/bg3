//! One bot at a time: two would fight over the same game (each undoing the other's orders).
//!
//! The bot holds an exclusive lock (`flock`) on `bot.lock` in its state folder while it runs; a second bot finds it
//! taken and refuses to start. The lock goes with the process (the file is closed on exit, however the bot ends).

use std::fs::File;
use std::os::fd::AsRawFd;
use std::path::Path;

/// The lock, held while the value lives.
#[derive(Debug)]
pub struct BotLock {
    /// the locked file (closing it releases the lock)
    _file: File,
}

impl BotLock {
    /// Takes the lock in `state_dir`; None when another bot holds it.
    pub fn take(state_dir: &Path) -> std::io::Result<Option<BotLock>> {
        std::fs::create_dir_all(state_dir)?;
        let file = File::options().create(true).truncate(false).write(true).open(state_dir.join("bot.lock"))?;
        // SAFETY: flock on a descriptor this function owns.
        let taken = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        Ok(taken.then_some(BotLock { _file: file }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_bot_finds_the_lock_taken_until_the_first_ends() {
        let dir = tempfile::tempdir().unwrap();
        let first = BotLock::take(dir.path()).unwrap();
        assert!(first.is_some());
        assert!(BotLock::take(dir.path()).unwrap().is_none(), "taken");
        drop(first);
        assert!(BotLock::take(dir.path()).unwrap().is_some(), "free again");
    }
}
