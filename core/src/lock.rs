//! One save of the committed Map at a time, in the three languages.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Held while a Map is written. The system releases it when it is dropped, or when its process ends, however it ends:
/// nothing has to guess from its age whether the process that took it is still there.
pub struct SaveLock(Option<File>);

impl SaveLock {
    /// False on a disk without locks (some network shares): nothing keeps another save away.
    pub fn held(&self) -> bool {
        self.0.is_some()
    }
}

/// The lock at `path`, or `None` when another process still holds it after `wait`. The file stays: removing it would let
/// two processes hold two files of the same name.
pub fn take(path: &Path, wait: Duration) -> io::Result<Option<SaveLock>> {
    let file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(SaveLock(Some(file)))),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::WouldBlock) => return Ok(None),
            // a disk without locks: the Map read before is still compared with the one on the disk
            Err(TryLockError::Error(e)) if e.kind() == io::ErrorKind::Unsupported => return Ok(Some(SaveLock(None))),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}
