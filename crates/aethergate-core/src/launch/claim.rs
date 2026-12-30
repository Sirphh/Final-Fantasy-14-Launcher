//! Only one launcher may start the game at a time, across windows, `--launch`
//! and both frontends.
use crate::files;
use std::{
    fs::{self, File, TryLockError},
    io,
};

/// Held from the last check for a running game until the attempt ends. The system
/// releases it if the launcher exits or crashes, so it can never be left behind.
pub(super) struct Claim(Option<File>);

impl Claim {
    /// None means another launcher is starting the game. Missing lock support, such as
    /// a read-only or network cache folder, must not prevent Play.
    pub(super) fn acquire() -> Option<Self> {
        let Ok(file) = open() else {
            return Some(Self(None));
        };
        match file.try_lock() {
            Ok(()) => Some(Self(Some(file))),
            Err(TryLockError::WouldBlock) => None,
            Err(TryLockError::Error(_)) => Some(Self(None)),
        }
    }

    #[cfg(test)]
    pub(super) fn unlocked() -> Self {
        Self(None)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        // A child being forked can briefly share this file. Closing it is not enough.
        if let Some(file) = &self.0 {
            let _ = file.unlock();
        }
    }
}

fn open() -> io::Result<File> {
    let directory = files::cache_root().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&directory)?;
    let mut options = File::options();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(directory.join("play.lock"))
}
